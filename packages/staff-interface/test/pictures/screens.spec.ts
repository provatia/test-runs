/**
 * Each screen of the staff interface as `pnpm build` writes it, in each of
 * its states, on a laptop and on a phone, with no control over another, and
 * compared with its committed screenshot. The variants change colours alone,
 * which the gallery compares for each component.
 */
import { readdir } from "node:fs/promises";

import { expect, type Page, type Request, test } from "@playwright/test";
import { layoutFailures } from "@provatia/browser-testing/layout";
import { answerWith } from "@provatia/platform-testing/stand-in";

import { ALL_ENGLISH } from "../strings.ts";
import { otherScreens, screens } from "./screens.ts";
import { fileAt, NOW, ORGANIZATION } from "./stand-in.ts";

/** A laptop, and the smallest phone the interface serves. */
const DEVICES = {
  laptop: { viewport: { width: 1280, height: 800 } },
  phone: {
    viewport: { width: 320, height: 800 },
    isMobile: true,
    hasTouch: true,
  },
};

/** Each state of each screen, by its name. */
const STATES = [
  ...Object.values(screens(ALL_ENGLISH)).flatMap((states) =>
    Object.entries(states),
  ),
  ...Object.entries(otherScreens(ALL_ENGLISH)),
];

/** The first state of each screen, by its name, and every other screen. */
const FIRST_STATES = new Set([
  ...Object.values(screens(ALL_ENGLISH)).map(
    (states) => Object.keys(states)[0],
  ),
  ...Object.keys(otherScreens(ALL_ENGLISH)),
]);

/**
 * The file of the picture of the state `name` in a window `width` wide. A
 * phone has one of the first state of a screen alone: what another changes,
 * the laptop shows, and that it fits a phone, `layoutFailures`.
 */
function pictureOf(name: string, width: number): string | undefined {
  return width === DEVICES.laptop.viewport.width || FIRST_STATES.has(name)
    ? `${name.replace(/\W+/g, "-")}--${String(width)}.png`
    : undefined;
}

/** For how long a page that is whole asks for nothing and changes nothing. */
const QUIET_MILLISECONDS = 500;

/**
 * How long a page may take to show its heading, and its picture to be taken:
 * on a loaded machine, whose container emulates another processor, some of
 * each took more than 12 seconds.
 */
const PATIENCE_MILLISECONDS = 60_000;

/**
 * What resolves once `page`, which has not been opened yet, is whole: it
 * shows its heading, and has nothing under way. The load state
 * `networkidle` is reached once, and waits for nothing asked for later. A
 * request that `unanswered` names never ends, and is not waited for.
 */
function wholeness(
  page: Page,
  unanswered: () => readonly string[],
): () => Promise<void> {
  const underWay = new Set<Request>();
  page.on("request", (request) => underWay.add(request));
  const end = (request: Request) => {
    underWay.delete(request);
  };
  page.on("requestfinished", end);
  page.on("requestfailed", end);
  return async () => {
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible({
      timeout: PATIENCE_MILLISECONDS,
    });
    do {
      await page.evaluate(
        (quiet) =>
          new Promise<void>((resolve) => {
            let timer = 0;
            const wait = () => {
              clearTimeout(timer);
              timer = window.setTimeout(resolve, quiet);
            };
            new MutationObserver(wait).observe(document, {
              attributes: true,
              characterData: true,
              childList: true,
              subtree: true,
            });
            // What changes in a shadow tree of the player shows in the size.
            new ResizeObserver(wait).observe(document.documentElement);
            wait();
          }),
        QUIET_MILLISECONDS,
      );
    } while (underWay.size > 0 && unanswered().length === 0);
    await expect(
      page.getByRole("status").filter({ hasText: ALL_ENGLISH.fetching }),
    ).toHaveCount(0);
  };
}

/**
 * Makes the window of `page` as tall as what it shows. Nothing is scrolled
 * then: where a phone is scrolled to, and with it the place of its bar,
 * changes from one picture to the next.
 */
async function showWhole(
  page: Page,
  width: number,
  whole: () => Promise<void>,
): Promise<void> {
  const heightOf = () =>
    page.evaluate(() => document.documentElement.scrollHeight);
  let height = 0;
  while (height !== (await heightOf())) {
    height = await heightOf();
    await page.setViewportSize({ width, height });
    await whole();
  }
}

// Playwright compares the pictures of the tests there are, and leaves those
// of a state that was renamed or removed.
test("every picture is of a state of a screen", async () => {
  const compared = new Set(
    Object.values(DEVICES).flatMap(({ viewport }) =>
      STATES.map(([name]) => pictureOf(name, viewport.width)),
    ),
  );
  const kept = await readdir(new URL("screenshots", import.meta.url));
  expect(kept.filter((file) => !compared.has(file))).toEqual([]);
});

for (const [device, options] of Object.entries(DEVICES)) {
  test.describe(device, () => {
    test.use(options);
    const { width } = options.viewport;
    for (const [name, { at, answers = {}, then }] of STATES) {
      /**
       * platform/staff-interface/accessibility#Screen changed
       * platform/staff-interface/accessibility#Text enlarged on a phone
       * platform/staff-interface/accessibility#Three things to do with a candidate on a phone
       */
      test(`screen: ${name}`, async ({ page }) => {
        await page.clock.setFixedTime(NOW);
        // The editor draws orders and names by chance, which would differ each
        // time. A multiple of the numbers up to 10 draws the first of as many
        // places, however many were drawn before it, and no name twice.
        await page.addInitScript(() => {
          let drawn = 0;
          crypto.getRandomValues = (values) => {
            if (values instanceof Uint32Array) {
              values.fill(drawn);
              drawn += 2520;
            }
            return values;
          };
        });
        const unanswered = await answerWith(page, fileAt, {
          ...ORGANIZATION,
          ...answers,
        });
        const whole = wholeness(page, unanswered);
        await page.goto(at);
        await whole();
        await then?.(page);
        await whole();
        // What moves under the pointer as the window grows shows at times
        // that it is pointed at, and at others not.
        await page.mouse.move(0, 0);
        await showWhole(page, width, whole);
        const picture = pictureOf(name, width);
        if (picture !== undefined) {
          await expect(page).toHaveScreenshot(picture, {
            timeout: PATIENCE_MILLISECONDS,
          });
        }
        // platform/staff-interface/accessibility "Minimum width"; after the
        // picture, since a menu keeps the place it took beside larger text.
        expect(await layoutFailures(page)).toEqual([]);
        expect(unanswered()).toEqual([]);
      });
    }
  });
}
