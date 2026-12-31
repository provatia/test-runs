/**
 * The two ways a person operates a page without a mouse: the keyboard alone,
 * and touch. Each hand presses and types as such a person does, and checks
 * each screen it meets for the first time as such a person needs it.
 */
import { expect, type Locator, type Page } from "@playwright/test";
import { layoutFailures } from "@provatia/browser-testing/layout";
import type { AcceptedIncomplete } from "@provatia/browser-testing/wcag";
import { wcagFailures } from "@provatia/platform-testing/screen-check";
import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";

/** A hand that operates the candidate pages. */
export interface Hand {
  /** Which hand it is. */
  readonly by: "keyboard" | "touch";
  /** Reaches `control` and activates it, by `key` where a key does. */
  press(control: Locator, key?: "Enter" | "Space" | "ArrowDown"): Promise<void>;
  /** Reaches `field` and types `text` at its end. */
  type(field: Locator, text: string): Promise<void>;
  /** Reaches the drop-down `list` and chooses its option `option`. */
  choose(list: Locator, option: string): Promise<void>;
  /** Presses `key` on the control the hand is on. */
  key(key: "ArrowDown" | "ArrowUp"): Promise<void>;
  /**
   * Checks the screen, the first time a screen of its kind is met: every
   * control within reach of the hand, and, by the keyboard in Chromium, no
   * failure of a rule of WCAG 2.2 level AA that axe-core tests, in any
   * variant of the default theme. A list over the question, `isTransient`,
   * which closes as the focus leaves it, is checked by axe-core alone.
   */
  checkScreen(isTransient?: boolean): Promise<void>;
  /** Expects the focus to be where the candidate sees it. */
  expectFocusShown(): Promise<void>;
}

/** The presses of Tab after which a control counts as out of reach. */
const MAX_TAB_PRESSES = 300;

/** What the page is given to look at its controls with. */
interface Screen {
  /**
   * The controls a candidate can reach, through open shadow roots: shown,
   * neither disabled nor inert, and outside frames, which hold their own.
   */
  readonly controls: () => Element[];
  /** The parent of `element` in the tree that is drawn. */
  readonly parent: (element: Element) => Element | null;
  /** Whether `outer` is `inner` or holds it, in the tree that is drawn. */
  readonly holds: (outer: Element, inner: Element | null) => boolean;
  /** The element drawn at a point, through open shadow roots. */
  readonly at: (x: number, y: number) => Element | null;
  /** `element` as a message names it. */
  readonly describe: (element: Element) => string;
  /** The element that has the focus, through open shadow roots. */
  readonly focused: () => Element | null;
}

/** Gives the page `Screen`, as `provatiaScreen`, before its scripts run. */
function giveScreen(): void {
  const parent = (element: Element): Element | null =>
    element.assignedSlot ??
    element.parentElement ??
    (element.getRootNode() as Partial<ShadowRoot>).host ??
    null;
  const every = (root: Document | ShadowRoot): Element[] =>
    [...root.querySelectorAll("*")].flatMap((element) => [
      element,
      ...(element.shadowRoot === null ? [] : every(element.shadowRoot)),
    ]);
  const screen: Screen = {
    controls: () =>
      every(document).filter(
        (element) =>
          element.matches(
            'a[href], button, input:not([type="hidden"]), select, textarea, [tabindex]:not([tabindex="-1"]), [contenteditable="true"]',
          ) &&
          !element.matches(":disabled") &&
          element.closest("[inert]") === null &&
          element.checkVisibility({ visibilityProperty: true }),
      ),
    parent,
    holds: (outer, inner) => {
      for (let at = inner; at !== null; at = parent(at)) {
        if (at === outer) {
          return true;
        }
      }
      return false;
    },
    at: (x, y) => {
      let hit = document.elementFromPoint(x, y);
      while (hit?.shadowRoot != null) {
        const inner = hit.shadowRoot.elementFromPoint(x, y);
        if (inner === null || inner === hit) {
          break;
        }
        hit = inner;
      }
      return hit;
    },
    describe: (element) =>
      `${element.tagName.toLowerCase()}${
        element.hasAttribute("part")
          ? `[part=${element.getAttribute("part") ?? ""}]`
          : ""
      } "${(element.getAttribute("aria-label") ?? element.textContent)
        .trim()
        .replace(/\s+/g, " ")
        .slice(0, 60)}"`,
    focused: () => {
      let focused = document.activeElement;
      while (focused?.shadowRoot?.activeElement != null) {
        focused = focused.shadowRoot.activeElement;
      }
      return focused === document.body || focused === document.documentElement
        ? null
        : focused;
    },
  };
  Object.assign(globalThis, { provatiaScreen: screen });
}

/**
 * Resolves once the player, where the page shows one, keeps its bars from
 * covering what takes the focus: its code for that loads after the question.
 */
async function untilBarsAreWatched(page: Page): Promise<void> {
  if ((await page.locator("provatia-player .bottom").count()) > 0) {
    await page
      .locator('[style*="scroll-padding"], [data-scrolls]')
      .first()
      .waitFor({ state: "attached" });
  }
}

/**
 * What is wrong with where the focus is, or `null`: lost to the page
 * itself, on a control that shows no ring, or out of sight or under
 * something else. A heading or a region the page moves the focus to, out
 * of the order of Tab, needs no ring.
 */
function focusProblem(): string | null {
  const screen = (globalThis as unknown as { provatiaScreen: Screen })
    .provatiaScreen;
  const focused = screen.focused();
  if (focused === null) {
    return "lost";
  }
  // A frame holds controls of its own, and the browser's controls of a
  // recording draw their own ring.
  if (
    focused instanceof HTMLIFrameElement ||
    (focused instanceof HTMLMediaElement && focused.controls)
  ) {
    return null;
  }
  // A hotspot of a picture has its ring drawn in its own shape.
  const drawn = focused.querySelector(".focus-line");
  const hasRing = (element: Element) => {
    const { outlineStyle, outlineWidth } = getComputedStyle(element);
    return (
      (outlineStyle !== "none" && parseFloat(outlineWidth) > 0) ||
      (element === focused &&
        drawn !== null &&
        getComputedStyle(drawn).display !== "none")
    );
  };
  // A choice draws the ring of its hidden control around itself.
  let ring: Element | null = focused;
  for (let up = 0; ring !== null && up < 4 && !hasRing(ring); up += 1) {
    ring = screen.parent(ring);
  }
  if (ring === null || !hasRing(ring)) {
    if (focused.getAttribute("tabindex") !== "-1") {
      return `no ring around ${screen.describe(focused)}`;
    }
    // Where the page starts a screen reader, which may be a heading shown
    // to it alone; the next Tab goes on from there.
    return null;
  }
  const box = ring.getBoundingClientRect();
  if (
    box.bottom <= 0 ||
    box.top >= innerHeight ||
    box.right <= 0 ||
    box.left >= innerWidth
  ) {
    return `out of sight: ${screen.describe(focused)}`;
  }
  if (box.height > innerHeight / 2) {
    return null;
  }
  const hit = screen.at(
    Math.min(Math.max(box.left + box.width / 2, 0), innerWidth - 1),
    Math.min(Math.max(box.top + box.height / 2, 0), innerHeight - 1),
  );
  return hit === null || screen.holds(ring, hit) || screen.holds(hit, ring)
    ? null
    : `${screen.describe(focused)} under ${screen.describe(hit)}`;
}

/**
 * Gives the top of the page the focus, from where Tab goes to the first
 * control. In Firefox 159 the Tab that Playwright presses once the focus has
 * left the page gives it to the second.
 */
function startAtTop(): void {
  document.body.tabIndex = -1;
  document.body.focus();
  document.body.removeAttribute("tabindex");
}

/** Whether `control` has the focus, through shadow roots. */
function hasFocus(control: Locator): Promise<boolean> {
  return control.evaluate((element) => {
    const root = element.getRootNode() as Document | ShadowRoot;
    return element === root.activeElement;
  });
}

/**
 * Notes, on the page, which kinds of screens have been checked, and says
 * whether the screen shown is of a kind not checked yet: its heading,
 * without numbers, and the kinds of its controls, each by its element,
 * type, role, part, and the component that shows it.
 */
function isNewScreen(page: Page, checked: Set<string>): Promise<boolean> {
  return page
    .evaluate(() => {
      const screen = (globalThis as unknown as { provatiaScreen: Screen })
        .provatiaScreen;
      const kinds = screen
        .controls()
        .map((element) =>
          [
            element.tagName,
            element.getAttribute("type"),
            element.getAttribute("role"),
            element.getAttribute("part"),
            (element.getRootNode() as Partial<ShadowRoot>).host?.tagName,
          ].join(":"),
        );
      const heading = document.querySelector("h1")?.textContent ?? "";
      return [heading.replace(/\d+/g, "#").trim(), ...new Set(kinds)]
        .sort()
        .join(" ");
    })
    .then((kind) => {
      const isNew = !checked.has(kind);
      checked.add(kind);
      return isNew;
    });
}

/**
 * What axe-core leaves undecided that the runs accept: the contrast of
 * text that something lies over as the screen is checked, and of an empty
 * field that shows dashes, and a recording that starts by itself.
 */
const ACCEPTED: readonly AcceptedIncomplete[] = [
  {
    rule: "no-autoplay-audio",
    holds:
      "A recording that starts by itself, as IELTS's Listening does, offers no control of its own, so axe-core cannot tell how the candidate stops it; the player gives every recording a volume control, which success criterion 1.4.2 accepts, and the walk turns it down and up.",
  },
  {
    rule: "color-contrast",
    messageKey: "bgOverlap",
    holds:
      "A notice, a bar, or the list of questions lies over the text at the moment of the check, and the text is read once it is scrolled clear or the list closes: the hands bring every control clear of them, and the player's tests hold that the question scrolls clear of the notices and the moves.",
  },
  {
    rule: "color-contrast",
    messageKey: "emptyValue",
    elements: ["input"],
    part: "dashes",
    holds:
      "An empty field beneath dashes shows no text of its own; the tests of @provatia/tokens hold its dashes to the contrast of text on the field.",
  },
];

/** The engine of the browser of `page`. */
function engineOf(page: Page): string | undefined {
  return page.context().browser()?.browserType().name();
}

/**
 * Expects no rule of WCAG 2.2 level AA that axe-core tests to fail, in
 * Chromium alone: the other engines show the same screens, and Firefox 159
 * crashes where axe-core and Playwright both read what one element is named
 * by (`ariaLabelledByElements`).
 */
async function expectWcag(page: Page): Promise<void> {
  if (engineOf(page) !== "chromium") {
    return;
  }
  expect(await wcagFailures(page, ACCEPTED), "WCAG 2.2 AA failures").toEqual(
    {},
  );
}

/**
 * The keyboard alone: Tab reaches each control, and the focus is checked
 * after every key. Tab goes once around each new screen, and reaches every
 * control on it.
 */
export async function keyboard(page: Page): Promise<Hand> {
  await page.addInitScript(giveScreen);
  // Safari on a Mac passes over buttons unless the person sets it otherwise,
  // and reaches them with Option held.
  const key =
    engineOf(page) === "webkit" && process.platform === "darwin"
      ? "Alt+Tab"
      : "Tab";
  const checked = new Set<string>();
  // WebKit scrolls to what takes the focus from a timer of 0 ms
  // (`LocalFrameView::scheduleScrollToFocusedElement`), and the player scrolls
  // a control out from under its bars in the frame after the focus moves,
  // before the browser draws it.
  const problem = async () => {
    await page.evaluate(
      () =>
        new Promise((resolve) => {
          setTimeout(() => requestAnimationFrame(resolve));
        }),
    );
    return page.evaluate(focusProblem);
  };
  const expectFocusShown = async () => {
    await expect.poll(problem, { message: "where the focus is" }).toBeNull();
  };
  /**
   * Presses Tab and expects the focus shown, or, where `mayLeave`, gone
   * from the page, as it is once past the last control; says whether it
   * is gone.
   */
  const tab = async (mayLeave: boolean): Promise<boolean> => {
    await page.keyboard.press(key);
    const found = await problem();
    if (found === "lost" && mayLeave) {
      await page.evaluate(startAtTop);
      return true;
    }
    expect(found, "where the focus is after Tab").toBeNull();
    return false;
  };
  /** Moves the focus with Tab until `control` has it. */
  const reach = async (control: Locator) => {
    await control.waitFor();
    let left = false;
    for (let presses = 0; !(await hasFocus(control)); presses += 1) {
      if (presses === MAX_TAB_PRESSES) {
        throw new Error(`Tab does not reach ${control.toString()}`);
      }
      // The focus leaves the page once, between its last control and its
      // first.
      left = await tab(!left);
    }
  };
  return {
    by: "keyboard",
    async press(control, key = "Enter") {
      await reach(control);
      await page.keyboard.press(key === "Space" ? " " : key);
    },
    async type(field, text) {
      await reach(field);
      await page.keyboard.press("End");
      await page.keyboard.type(text);
    },
    async choose(list, option) {
      await reach(list);
      await page.keyboard.type(option);
    },
    async key(key) {
      await page.keyboard.press(key);
      await expectFocusShown();
    },
    async checkScreen(isTransient = false) {
      if (!(await isNewScreen(page, checked))) {
        return;
      }
      const hasControls = await page.evaluate(
        () =>
          (
            globalThis as unknown as { provatiaScreen: Screen }
          ).provatiaScreen.controls().length > 0,
      );
      if (isTransient || !hasControls) {
        await expectWcag(page);
        return;
      }
      await untilBarsAreWatched(page);
      await page.evaluate(() => {
        Object.assign(globalThis, { provatiaReached: new Set<Element>() });
      });
      const note = () =>
        page.evaluate(() => {
          const { provatiaScreen, provatiaReached } = globalThis as unknown as {
            provatiaScreen: Screen;
            provatiaReached: Set<Element>;
          };
          const focused = provatiaScreen.focused();
          if (focused === null) {
            return { reached: "none", toolbar: 0 } as const;
          }
          // The browser's controls of a recording keep the focus on it
          // through several presses.
          const last = (globalThis as unknown as { provatiaLast?: Element })
            .provatiaLast;
          Object.assign(globalThis, { provatiaLast: focused });
          if (provatiaReached.has(focused)) {
            return {
              reached: focused === last ? "same" : "again",
              toolbar: 0,
            } as const;
          }
          // The control, and each host that hands it the focus.
          for (
            let at: Element | undefined = focused;
            at !== undefined;
            at = (at.getRootNode() as Partial<ShadowRoot>).host
          ) {
            provatiaReached.add(at);
          }
          let toolbar: Element | null = focused;
          while (
            toolbar !== null &&
            toolbar.getAttribute("role") !== "toolbar"
          ) {
            toolbar = provatiaScreen.parent(toolbar);
          }
          // A toolbar is one stop of Tab, and the arrow keys go through its
          // controls.
          const controls =
            toolbar
              ?.querySelector("slot")
              ?.assignedElements({ flatten: true }) ?? [];
          return {
            reached: "new",
            toolbar: controls.filter((control) => control.checkVisibility())
              .length,
          } as const;
        });
      let left = false;
      let wentAround = false;
      for (let presses = 0; presses < MAX_TAB_PRESSES; presses += 1) {
        left = await tab(!left);
        wentAround ||= left;
        const { reached, toolbar } = await note();
        // Past the last control and back, a screen of one control is
        // reached as the same.
        if (reached === "again" || (reached === "same" && wentAround)) {
          break;
        }
        for (let step = 1; step < toolbar; step += 1) {
          await page.keyboard.press("ArrowRight");
          expect(await problem(), "where the focus is in a toolbar").toBeNull();
          await note();
        }
      }
      const unreached = await page.evaluate(() => {
        const { provatiaScreen, provatiaReached } = globalThis as unknown as {
          provatiaScreen: Screen;
          provatiaReached: Set<Element>;
        };
        // Tab stops once at a group of radio buttons, whose arrow keys go
        // through them.
        const isOfGroupReached = (element: Element) =>
          [...provatiaReached].some((other) =>
            element.getAttribute("role") === "radio"
              ? element.closest('[role="radiogroup"]')?.contains(other)
              : element instanceof HTMLInputElement &&
                element.type === "radio" &&
                other instanceof HTMLInputElement &&
                other.type === "radio" &&
                other.name === element.name &&
                other.getRootNode() === element.getRootNode(),
          );
        return provatiaScreen
          .controls()
          .filter(
            (element) =>
              !provatiaReached.has(element) && !isOfGroupReached(element),
          )
          .map((element) => provatiaScreen.describe(element));
      });
      expect(unreached, "controls Tab does not reach").toEqual([]);
      await expectWcag(page);
    },
    expectFocusShown,
  };
}

/**
 * Touch: each control is tapped, which fails where something else would
 * take the tap. No new screen has a failure of its layout, and each of its
 * controls is at least 24 pixels each way and can be brought into sight,
 * within the sides of the screen and clear of what stays on it. Axe-core
 * checks the same screens in the keyboard's runs.
 */
export async function touch(page: Page): Promise<Hand> {
  await page.addInitScript(giveScreen);
  const checked = new Set<string>();
  // Two taps at one place within this time are one double tap, whose second
  // the pages ignore.
  let isDoubleTapUntil = 0;
  return {
    by: "touch",
    async press(control) {
      await page.waitForTimeout(Math.max(0, isDoubleTapUntil - Date.now()));
      await control.tap();
      isDoubleTapUntil = Date.now() + DOUBLE_CLICK_MILLISECONDS + 1;
    },
    async type(field, text) {
      await field.tap();
      await page.keyboard.press("End");
      await page.keyboard.type(text);
    },
    async choose(list, option) {
      // A tap opens the browser's own picker, which no tap on the page
      // reaches.
      await list.selectOption(option);
    },
    async key(key) {
      await page.keyboard.press(key);
    },
    async checkScreen(isTransient = false) {
      if (!(await isNewScreen(page, checked))) {
        return;
      }
      expect(await layoutFailures(page)).toEqual([]);
      if (isTransient) {
        return;
      }
      const outOfReach = await page.evaluate(async () => {
        const screen = (globalThis as unknown as { provatiaScreen: Screen })
          .provatiaScreen;
        const found: string[] = [];
        // WCAG 2.2, 2.5.8 Target Size (Minimum), but for a target in a
        // line of text.
        const MIN_TARGET = 24;
        // A control shown only once the keyboard is on it, as the button
        // that enters a code typed, is not one to tap.
        const isShownToKeys = (control: Element) =>
          getComputedStyle(control).clipPath === "inset(50%)";
        for (const control of screen
          .controls()
          .filter((control) => !isShownToKeys(control))) {
          // A choice may draw itself over its own control, and take the
          // tap for it.
          const shown =
            control instanceof HTMLInputElement &&
            ["radio", "checkbox"].includes(control.type)
              ? (screen.parent(control) ?? control)
              : control;
          shown.scrollIntoView({ block: "center", behavior: "instant" });
          await new Promise(requestAnimationFrame);
          // The button that starts a recording leaves once it plays.
          if (!shown.isConnected) {
            continue;
          }
          const box = shown.getBoundingClientRect();
          const hit = screen.at(
            box.left + box.width / 2,
            box.top + Math.min(box.height / 2, innerHeight / 2),
          );
          if (box.left < 0 || box.right > innerWidth + 0.5) {
            found.push(`${screen.describe(control)} beyond the screen's side`);
          } else if (
            getComputedStyle(shown).display !== "inline" &&
            (box.width < MIN_TARGET || box.height < MIN_TARGET)
          ) {
            found.push(
              `${screen.describe(control)} smaller than ${String(MIN_TARGET)} pixels`,
            );
          } else if (
            hit === null ||
            !(screen.holds(shown, hit) || screen.holds(hit, shown))
          ) {
            found.push(
              `${screen.describe(control)} under ${hit === null ? "nothing" : screen.describe(hit)}`,
            );
          }
        }
        scrollTo(0, 0);
        return found;
      });
      expect(outOfReach, "controls out of reach").toEqual([]);
    },
    async expectFocusShown() {
      // A tap moves no focus the candidate follows.
    },
  };
}
