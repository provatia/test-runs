/**
 * The parts of the screen check of the assessment platform's interfaces
 * that a Playwright test of a screen runs on its page: the variants of the
 * default theme the screen is shown in, the axe-core rules of WCAG 2.2
 * level AA, the strings it shows, and the requests it makes, each to an
 * endpoint of the published API description.
 */
import { readFileSync } from "node:fs";
import { expect, type Locator, type Page } from "@playwright/test";
import { layoutFailures } from "@provatia/browser-testing/layout";
import {
  type AcceptedIncomplete,
  shownParts,
  type WcagFinding,
  wcagFindings,
  wcagResults,
} from "@provatia/browser-testing/wcag";
import { kernelUrl } from "@provatia/kernel-testing/environment";
import { type Variant, VARIANTS } from "@provatia/tokens";

/** The published descriptions of the two APIs. */
const DESCRIPTIONS = {
  platform: new URL("../../../docs/platform-api/openapi.json", import.meta.url),
  kernel: new URL("../../../docs/kernel-api/openapi.json", import.meta.url),
};

/**
 * The tag under which each description names the endpoints a candidate's
 * browser requests.
 */
const CANDIDATE_TAG = "candidate";

/** The media features that select each variant of the default theme. */
const VARIANT_MEDIA: Readonly<
  Record<
    Variant,
    { colorScheme: "light" | "dark"; contrast: "no-preference" | "more" }
  >
> = {
  light: { colorScheme: "light", contrast: "no-preference" },
  dark: { colorScheme: "dark", contrast: "no-preference" },
  "high-contrast": { colorScheme: "light", contrast: "more" },
};

/** A request of an API a page made. */
export interface ApiRequest {
  readonly method: string;
  readonly origin: string;
  /** Its path, without the query. */
  readonly path: string;
}

/** An operation of the description, as a method and a path's pattern. */
interface Operation {
  readonly method: string;
  readonly path: RegExp;
}

/**
 * The operations the description of `api` names, those of the tag `tag`
 * alone when it is given.
 */
function describedOperations(
  api: keyof typeof DESCRIPTIONS,
  tag?: string,
): Operation[] {
  const description = JSON.parse(readFileSync(DESCRIPTIONS[api], "utf8")) as {
    paths: Record<string, Record<string, { tags?: string[] }>>;
  };
  return Object.entries(description.paths).flatMap(([path, operations]) =>
    Object.entries(operations)
      .filter(([, { tags }]) => tag === undefined || tags?.includes(tag))
      .map(([method]) => ({
        method: method.toUpperCase(),
        path: new RegExp(
          `^${path.replace(/[.*+?^$()|[\]\\]/g, "\\$&").replace(/\{[^}]+\}/g, "[^/]+")}$`,
        ),
      })),
  );
}

/** Whether `made` is of one of `operations`. */
function isOf(operations: readonly Operation[], made: ApiRequest): boolean {
  return operations.some(
    ({ method, path }) => method === made.method && path.test(made.path),
  );
}

/**
 * Records the requests `page` makes with `fetch` or `XMLHttpRequest`, as
 * the screens make every request of the API; the returned list grows with
 * each.
 */
export function recordApiRequests(page: Page): ApiRequest[] {
  const recorded: ApiRequest[] = [];
  page.on("request", (made) => {
    if (["fetch", "xhr"].includes(made.resourceType())) {
      const { origin, pathname: path } = new URL(made.url());
      recorded.push({ method: made.method(), origin, path });
    }
  });
  return recorded;
}

/**
 * The requests of `requests`, but for the player's to the kernel's
 * candidate endpoints, as of a preview or of an attempt.
 */
function withoutPlayers(requests: readonly ApiRequest[]): ApiRequest[] {
  const operations = describedOperations("kernel", CANDIDATE_TAG);
  const kernel = new URL(kernelUrl()).origin;
  return requests.filter(
    (made) => made.origin !== kernel || !isOf(operations, made),
  );
}

/**
 * The requests of `requests` that no operation of the assessment platform's
 * description names, but for the player's to the kernel.
 */
export function undescribedRequests(
  requests: readonly ApiRequest[],
): ApiRequest[] {
  const operations = describedOperations("platform");
  return withoutPlayers(requests).filter((made) => !isOf(operations, made));
}

/**
 * The requests of `requests`, those of a page of a candidate, that are to
 * no candidate endpoint of the assessment platform or of the kernel.
 */
export function requestsOutsideCandidateEndpoints(
  requests: readonly ApiRequest[],
): ApiRequest[] {
  const operations = describedOperations("platform", CANDIDATE_TAG);
  return withoutPlayers(requests).filter((made) => !isOf(operations, made));
}

/**
 * Shows `page` in `variant`, by the media features that select it, and
 * resolves once no transition of its colours to the variant's runs. One
 * whose element the page renders anew meanwhile is cancelled, which
 * rejects its `finished`, and may leave another in its place.
 */
async function showVariant(page: Page, variant: Variant): Promise<void> {
  await page.emulateMedia(VARIANT_MEDIA[variant]);
  await page.evaluate(async () => {
    // A document gives no animation of its shadow trees, which have their
    // own.
    const roots = (root: Document | ShadowRoot): (Document | ShadowRoot)[] => [
      root,
      ...[...root.querySelectorAll("*")].flatMap(({ shadowRoot }) =>
        shadowRoot === null ? [] : roots(shadowRoot),
      ),
    ];
    // One in a closed `details` stands still until it is opened.
    const isShown = ({ effect }: Animation) =>
      !(effect instanceof KeyframeEffect) ||
      effect.target?.checkVisibility() !== false;
    const running = () =>
      roots(document)
        .flatMap((root) => root.getAnimations())
        .filter(
          (animation) =>
            animation.playState === "running" && isShown(animation),
        );
    while (running().length > 0) {
      await Promise.allSettled(
        running().map((animation) => animation.finished),
      );
    }
  });
}

/**
 * The height of a window in which nothing on `page` scrolls, not even a
 * popover that opens at its foot.
 */
function heightOfAll(page: Page): Promise<number> {
  return page.evaluate(() => {
    let highest = 0;
    const visit = (root: Document | ShadowRoot): void => {
      for (const element of root.querySelectorAll("*")) {
        highest = Math.max(highest, element.scrollHeight);
        if (element.shadowRoot !== null) {
          visit(element.shadowRoot);
        }
      }
    };
    visit(document);
    return document.documentElement.scrollHeight + highest;
  });
}

/**
 * The results of the axe-core rules of WCAG 2.2 level AA on `page` that
 * fail a test, in each variant of the default theme, by variant, given the
 * undecided results the test accepts, `accepted`. The window is as high as
 * all it shows meanwhile: axe-core cannot tell the contrast of a text that
 * a bar at the foot covers, or the edge of what scrolls cuts, and counts a
 * target there as too small.
 */
export async function wcagFailures(
  page: Page,
  accepted: readonly AcceptedIncomplete[] = [],
): Promise<Partial<Record<Variant, WcagFinding[]>>> {
  const viewport = page.viewportSize();
  if (viewport === null) {
    throw new Error("The window of the page has no size");
  }
  const failures: Partial<Record<Variant, WcagFinding[]>> = {};
  await page.setViewportSize({ ...viewport, height: await heightOfAll(page) });
  for (const variant of VARIANTS) {
    await showVariant(page, variant);
    const results = await wcagResults(page);
    const found = wcagFindings(results, accepted, await shownParts(page));
    if (found.length > 0) {
      failures[variant] = found;
    }
  }
  await showVariant(page, "light");
  await page.setViewportSize(viewport);
  return failures;
}

/**
 * The strings `page` shows or announces: the text of each element shown,
 * apart from that of form fields, which holds what was entered, and the
 * `aria-label`, `alt`, and `title` of each element, those in open shadow
 * roots included.
 */
export async function shownStrings(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const strings: string[] = [];
    const add = (text: string | null | undefined) => {
      const trimmed = text?.trim() ?? "";
      if (trimmed !== "") {
        strings.push(trimmed);
      }
    };
    const visit = (element: Element): void => {
      if (element instanceof HTMLOptionElement) {
        add(element.text);
        return;
      }
      for (const name of ["aria-label", "alt", "title"]) {
        add(element.getAttribute(name));
      }
      if (element.matches("input, textarea, script, style")) {
        return;
      }
      const isShown = element.checkVisibility();
      for (const root of [element, element.shadowRoot]) {
        for (const child of root?.childNodes ?? []) {
          if (child instanceof Element) {
            visit(child);
          } else if (child instanceof Text && isShown) {
            add(child.textContent);
          }
        }
      }
    };
    visit(document.body);
    return strings;
  });
}

/** What stands for a piece of data in a string a locale's function gives. */
const DATA = "\uE000";

/** What stands for each digit of a number in such a string. */
const DIGIT = "\uE001";

/**
 * What a locale's function may be given: a piece of data, none, one, nothing,
 * and the numbers of one question and of several, as the player gives them.
 */
const ARGUMENTS: readonly unknown[] = [
  DATA,
  0,
  1,
  undefined,
  { first: DIGIT, last: DIGIT },
  { first: DIGIT, last: `${DIGIT}${DIGIT}` },
];

/** `text` as a regular expression matches it. */
function escaped(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/**
 * `text` without the stop, the comma, or the dot that parts it from what
 * stands before it.
 */
function withoutStop(text: string): string {
  return text.trim().replace(/^[,.\u00b7] ?/, "");
}

/** Every choice of `count` arguments among `ARGUMENTS`. */
function argumentsOf(count: number): unknown[][] {
  return count === 0
    ? [[]]
    : argumentsOf(count - 1).flatMap((given) =>
        ARGUMENTS.map((argument) => [...given, argument]),
      );
}

/**
 * Each string `strings`, an interface's strings in one locale, holds,
 * through its nested objects, as a pattern of the whole string, which may
 * begin with a capital where it begins what is said. One a function gives
 * matches whatever its arguments are, among `ARGUMENTS`, whose words may be
 * others for each. One that puts arguments together without a word of its own
 * is none: each argument is looked for by itself.
 */
function localePatterns(strings: object): RegExp[] {
  const found: RegExp[] = [];
  const visit = (value: unknown): void => {
    if (typeof value === "string") {
      if (/[\uE000\uE001]/.test(value) && !/\p{Letter}/u.test(value)) {
        return;
      }
      const text = escaped(withoutStop(value))
        .replaceAll(DATA, ".+")
        .replaceAll(new RegExp(`${DIGIT}+`, "g"), "\\d+");
      found.push(new RegExp(`^${text}$`, "is"));
    } else if (typeof value === "function") {
      const { length } = value;
      for (const given of argumentsOf(length)) {
        let string: unknown;
        try {
          string = (value as (...given: unknown[]) => unknown)(...given);
        } catch {
          // It takes no argument of this kind, and gives no string for it.
          continue;
        }
        visit(string);
      }
    } else if (typeof value === "object" && value !== null) {
      Object.values(value).forEach(visit);
    }
  };
  visit(strings);
  return found;
}

/**
 * Whether `shown` is a string of `patterns`, or several of them, one after
 * another with a space, a comma, a colon, or a dot between them, as a row tells of
 * a candidate their reference and where they stand.
 */
function isCovered(shown: string, patterns: readonly RegExp[]): boolean {
  const matches = (text: string) =>
    patterns.some((pattern) => pattern.test(text));
  const covered = new Map<string, boolean>();
  const isMadeOf = (text: string): boolean => {
    const known = covered.get(text);
    if (known !== undefined) {
      return known;
    }
    const is =
      matches(text) ||
      [...text.matchAll(/ \u00b7 |[,:]? /g)].some(
        ({ index, 0: between }) =>
          isMadeOf(text.slice(index + between.length)) &&
          matches(text.slice(0, index)),
      );
    covered.set(text, is);
    return is;
  };
  return isMadeOf(withoutStop(shown).replace(/,$/, ""));
}

/**
 * The strings `page` shows or announces that are neither of `strings`, the
 * interface's strings in the locale it is shown in, nor of `data`, what the
 * screen shows of the test's data, each whole or as a pattern.
 */
export async function stringsOutsideLocale(
  page: Page,
  strings: object,
  data: readonly (string | RegExp)[] = [],
): Promise<string[]> {
  const patterns = [
    /^$/,
    ...localePatterns(strings),
    ...data.map((each) =>
      typeof each === "string" ? new RegExp(`^${escaped(each)}$`) : each,
    ),
  ];
  return (await shownStrings(page)).filter(
    (shown) => !isCovered(shown, patterns),
  );
}

/**
 * The headings of `page` that skip a level, each with its text: one more
 * than a level below the heading before it, or a first one that is not of
 * level 1. A heading of an item in the player is the content's, and is in
 * the shadow tree of the item, which this does not enter.
 */
async function skippedHeadings(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const skipped: string[] = [];
    let before = 0;
    for (const heading of document.querySelectorAll("h1, h2, h3, h4, h5, h6")) {
      const level = Number(heading.tagName.slice(1));
      if (heading.checkVisibility()) {
        if (level > before + 1) {
          skipped.push(`${heading.tagName} ${heading.textContent}`);
        }
        before = level;
      }
    }
    return skipped;
  });
}

/**
 * The parts of the screen check that hold of whatever `page` shows: only
 * strings of `strings` and, of the test's data, `data`; headings that skip
 * no level; no failure of an axe-core rule of WCAG 2.2 level AA in any
 * variant, given the undecided results the test accepts, `accepted`; and no
 * failure of its layout, 320 CSS pixels wide too.
 */
export async function checkScreen(
  page: Page,
  strings: object,
  data: readonly (string | RegExp)[] = [],
  accepted: readonly AcceptedIncomplete[] = [],
): Promise<void> {
  expect(await stringsOutsideLocale(page, strings, data)).toEqual([]);
  expect(await skippedHeadings(page)).toEqual([]);
  expect(await wcagFailures(page, accepted)).toEqual({});
  expect(await layoutFailures(page)).toEqual([]);
  const viewport = page.viewportSize();
  await page.setViewportSize({ width: 320, height: 640 });
  expect(await layoutFailures(page)).toEqual([]);
  if (viewport !== null) {
    await page.setViewportSize(viewport);
  }
}

/** The presses of the Tab key after which `reach` gives a control up. */
const MAX_TAB_PRESSES = 200;

/**
 * Moves the focus of `page` with the Tab key until `control` has it, as a
 * staff member who uses a keyboard alone reaches it. Where the page has just
 * given it the focus, another key comes first, since Enter pressed at once is
 * left out there as the second of two presses.
 */
export async function reach(page: Page, control: Locator): Promise<void> {
  const isFocused = () =>
    control.evaluate((element) => {
      // The document's is the host of a control in a shadow root.
      const root = element.getRootNode() as Document | ShadowRoot;
      return element === root.activeElement;
    });
  await control.waitFor();
  if (await isFocused()) {
    await page.keyboard.press("Shift");
  }
  for (let presses = 0; !(await isFocused()); presses += 1) {
    if (presses === MAX_TAB_PRESSES) {
      throw new Error(
        `${control.toString()} does not take the focus within ${String(MAX_TAB_PRESSES)} presses of Tab`,
      );
    }
    await page.keyboard.press("Tab");
  }
}
