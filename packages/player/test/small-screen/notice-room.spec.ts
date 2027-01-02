/** The room that the notices leave to the controls of a small screen. */
import { expect, type Locator, type Page, test } from "@playwright/test";
import {
  resumeAttempt,
  startAttemptOf,
  suspendAttempt,
} from "@provatia/kernel-testing/management";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import { checkAnswers } from "@provatia/player-testing/end-test";
import { openHostPage } from "@provatia/player-testing/host-page";

import { startEssay } from "../essay.ts";

/** The edges of a box on the screen. */
interface Box {
  readonly top: number;
  readonly bottom: number;
}

/** Where `element` is on the screen. */
async function boxOf(element: Locator): Promise<Box> {
  return element.evaluate((shown) => {
    const { top, bottom } = shown.getBoundingClientRect();
    return { top, bottom };
  });
}

/**
 * Chooses `choice` without the focus or a key, so that nothing scrolls: an
 * answer that cannot be sent is what tells the player of a lost connection.
 */
async function answerUnseen(choice: Locator): Promise<void> {
  await choice.evaluate((input: HTMLInputElement) => {
    input.click();
  });
}

/** Resolves once a change is drawn, and with it what the change brings about. */
async function untilDrawn(page: Page): Promise<void> {
  await page.evaluate(
    () =>
      new Promise((drawn) => {
        requestAnimationFrame(() => requestAnimationFrame(drawn));
      }),
  );
}

/** The style that leaves room above and below the choices, to scroll them. */
const ROOM_AROUND =
  "provatia-player { --provatia-semantic-space-gap-section: 400px; }";

/** The style of a page whose text the browser shows at 200%. */
const LARGE_TEXT = "html { font-size: 200%; } body { margin: 0; }";

/** Resolves once the player has stated what its bars cover. */
async function untilBarsAreWatched(page: Page): Promise<void> {
  await page
    .locator('[style*="scroll-padding"]')
    .waitFor({ state: "attached" });
}

/**
 * Opens a question many screens long on a page with `style`, once the player
 * watches its bars.
 */
async function openLongQuestion(page: Page, style = ""): Promise<void> {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  await openHostPage(page, candidateSessionToken);
  await page.addStyleTag({
    content: `${style} provatia-player::part(item) { padding-block-end: 3000px; }`,
  });
  await untilBarsAreWatched(page);
}

/** The height of the bars above and below the question together. */
async function heightOfBars(page: Page): Promise<number> {
  return page
    .locator("provatia-player")
    .locator(".top, .bottom")
    .evaluateAll((bars: HTMLElement[]) =>
      bars.reduce((sum, bar) => sum + bar.offsetHeight, 0),
    );
}

/** How far the page is scrolled, in pixels. */
async function scrolled(page: Page): Promise<number> {
  return page.evaluate(() => window.scrollY);
}

/**
 * Presses Page Down; how far the page has gone, in pixels, once it rests. A
 * browser may scroll smoothly, and Chromium 159 loses a key that comes as such
 * a scroll ends.
 */
async function pageDown(page: Page): Promise<number> {
  const from = await scrolled(page);
  await page.keyboard.press("PageDown");
  let reading = from;
  await expect
    .poll(async () => {
      const before = reading;
      reading = await scrolled(page);
      return reading !== from && reading === before;
    })
    .toBe(true);
  return reading - from;
}

/** player/shell#Notice on the page before the end */
test("the notice covers no control of the page before the end, wherever it is scrolled, and is in sight once the end is asked for", async ({
  page,
}) => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  await openHostPage(page, candidateSessionToken);
  await checkAnswers(page);
  await page.route("**/end", (route) => route.abort());
  await page.locator('provatia-answer-check [part="end-test"]').click();
  const notice = page.locator("[data-notice]");
  await expect(notice).toBeInViewport({ ratio: 1 });

  const controls = await page.locator("provatia-answer-check button").all();
  expect(controls.length).toBeGreaterThan(2);
  const height = await page.evaluate(
    () => document.documentElement.scrollHeight,
  );
  for (let top = 0; top < height; top += 40) {
    await page.evaluate((to) => window.scrollTo(0, to), top);
    const covering = await boxOf(notice);
    for (const control of controls) {
      const box = await boxOf(control);
      expect(
        box.bottom <= covering.top || box.top >= covering.bottom,
        `${await control.innerText()}, scrolled by ${String(top)}`,
      ).toBe(true);
    }
  }
});

for (const [name, scroller, style] of [
  ["the page", "html", ""],
  ["the page, by what its body states,", "html", "body { overflow: auto; }"],
  [
    "a box of the host's",
    "body",
    "html, body { height: 100%; margin: 0; } html { overflow: hidden; } body { overflow: auto; }",
  ],
] as const) {
  /** player/shell#Focus under a notice */
  test(`a control of a question longer than the screen that takes the focus lies under neither the notice, the moves, nor the save state, where ${name} scrolls`, async ({
    page,
  }) => {
    // High enough for both bars to stay in place with the notice.
    await page.setViewportSize({ width: 320, height: 800 });
    const { candidateSessionToken } = await startAttemptOf(PLANETS);
    await openHostPage(page, candidateSessionToken);
    const choices = page.locator("input[data-choice-identifier]");
    await choices.first().waitFor();
    await page.addStyleTag({ content: `${style} ${ROOM_AROUND}` });
    await page.route("**/moves", (route) => route.abort());
    await page.locator('[part="next"]').focus();
    await page.keyboard.press("Enter");
    await expect(page.locator("[data-notice]")).toBeVisible();

    const top = page.locator("provatia-player .top");
    const bottom = page.locator("provatia-player .bottom");
    await expect(bottom).toHaveCSS("position", "sticky");
    await choices.first().focus();
    for (const [key, reached] of [
      ["ArrowDown", "ChoiceB"],
      ["ArrowDown", "ChoiceC"],
      ["ArrowUp", "ChoiceB"],
      ["ArrowUp", "ChoiceA"],
    ] as const) {
      const choice = page.locator(`input[data-choice-identifier="${reached}"]`);
      const before = key === "ArrowDown" ? "ArrowUp" : "ArrowDown";
      for (const covered of ["top", "bottom"] as const) {
        // On the screen, under a bar.
        const box = await boxOf(choice);
        await page.locator(scroller).evaluate(
          (shown, by) => {
            shown.scrollBy({ top: by, behavior: "instant" });
          },
          covered === "top" ? box.top - 10 : box.bottom - 800 + 10,
        );
        await page.keyboard.press(key);
        await expect(choice).toBeFocused();
        await expect
          .poll(
            async () => {
              const now = await boxOf(choice);
              return (
                now.top >= (await boxOf(top)).bottom &&
                now.bottom <= (await boxOf(bottom)).top
              );
            },
            { message: `${reached}, under the ${covered}`, timeout: 2000 },
          )
          .toBe(true);
        if (covered === "top") {
          await page.keyboard.press(before);
        }
      }
    }
  });
}

/** player/shell#Focus under a notice */
test("a choice above the moves comes out from under the notice that comes as an arrow key chooses it", async ({
  page,
  context,
}) => {
  // High enough for both bars to stay in place with the notice.
  await page.setViewportSize({ width: 320, height: 800 });
  await openLongQuestion(page, ROOM_AROUND);
  const choices = page.locator("input[data-choice-identifier]");
  const chosen = choices.nth(1);
  const bar = page.locator("provatia-player .bottom");
  const moves = await boxOf(bar);
  const { bottom } = await boxOf(chosen);
  await page.evaluate(
    (by) => {
      window.scrollBy({ top: by, behavior: "instant" });
    },
    bottom - moves.top + 10,
  );
  await context.setOffline(true);
  await choices.first().focus();
  await page.keyboard.press("ArrowDown");
  await expect(page.locator("[data-notice]")).toBeVisible();
  const { top } = await boxOf(bar);
  expect(top).toBeLessThan(moves.top - 10);
  await expect
    .poll(async () => (await boxOf(chosen)).bottom)
    .toBeLessThanOrEqual(top);
});

test("the page stays where it is as the code of the bars comes, though a choice under the moves has the focus", async ({
  page,
}) => {
  const { promise: held, resolve: letCome } =
    Promise.withResolvers<undefined>();
  await page.route("**/bars-*.js", async (route) => {
    await held;
    await route.continue();
  });
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  await openHostPage(page, candidateSessionToken);
  const choice = page.locator("input[data-choice-identifier]").first();
  await choice.waitFor();
  await page.addStyleTag({ content: ROOM_AROUND });
  await choice.evaluate((input) => {
    input.focus({ preventScroll: true });
    const { bottom } = input.getBoundingClientRect();
    window.scrollBy({ top: bottom - innerHeight + 10, behavior: "instant" });
  });
  const before = await scrolled(page);
  letCome(undefined);
  await untilBarsAreWatched(page);
  expect(await scrolled(page)).toBe(before);
});

/** player/shell#Question read with the keyboard */
test("a question longer than the screen goes on by as much with each Page Down, the first pressed as an arrow key moves the focus to a choice under the moves, and stays there as a notice comes and goes", async ({
  page,
  context,
}) => {
  await openLongQuestion(page);
  const choices = page.locator("input[data-choice-identifier]");
  await choices.nth(1).evaluate((next) => {
    const { bottom } = next.getBoundingClientRect();
    window.scrollBy({ top: bottom - innerHeight + 10, behavior: "instant" });
  });
  await choices.first().focus();
  await page.keyboard.press("ArrowDown");
  const step = await pageDown(page);
  expect(await pageDown(page)).toBe(step);

  const reading = await scrolled(page);
  const notice = page.locator("[data-notice]");
  await context.setOffline(true);
  await answerUnseen(choices.first());
  await expect(notice).toBeVisible();
  expect(await scrolled(page)).toBe(reading);
  await context.setOffline(false);
  await expect(notice).toHaveCount(0, { timeout: 20_000 });
  expect(await scrolled(page)).toBe(reading);
});

/** player/shell#Page Down where the bars take half of the screen */
test("Page Down goes on by no more than what can be read, where the bars take half of the screen", async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 1600 });
  await openLongQuestion(page, LARGE_TEXT);
  const room = await heightOfBars(page);
  await page.setViewportSize({ width: 320, height: 2 * room });
  await page.locator("input[data-choice-identifier]").first().focus();
  await pageDown(page);
  const above = await boxOf(page.locator("provatia-player .top"));
  const below = await boxOf(page.locator("provatia-player .bottom"));
  expect(below.top - above.bottom).toBe(room);
  const step = await pageDown(page);
  expect(step).toBeLessThanOrEqual(room);
  expect(step).toBeGreaterThan(room / 2);
});

/** player/shell#Text box reached with Tab */
test("the text box of an essay is wholly in sight between the bars once Tab has reached it", async ({
  page,
}) => {
  await openHostPage(page, (await startEssay()).candidateSessionToken);
  await page.addStyleTag({ content: ROOM_AROUND });
  await untilBarsAreWatched(page);
  const box = page.locator("provatia-player textarea");
  const { top } = await boxOf(box);
  const bar = page.locator("provatia-player .bottom");
  await page.evaluate(
    (by) => {
      window.scrollBy({ top: by, behavior: "instant" });
    },
    top + 40 - (await boxOf(bar)).top,
  );
  expect((await boxOf(box)).bottom).toBeGreaterThan((await boxOf(bar)).top);

  await box.evaluate((shown) => {
    const before = document.createElement("button");
    shown.before(before);
    before.focus({ preventScroll: true });
  });
  await page.keyboard.press("Tab");
  await expect(box).toBeFocused();
  await expect
    .poll(async () => (await boxOf(box)).bottom)
    .toBeLessThanOrEqual((await boxOf(bar)).top);
  expect((await boxOf(box)).top).toBeGreaterThanOrEqual(
    (await boxOf(page.locator("provatia-player .top"))).bottom,
  );
});

/** player/shell#Host page with a bar of its own */
test("what a host page keeps clear at its top stays clear beside the player's bar, and alone once the player is gone", async ({
  page,
}) => {
  await openLongQuestion(page, "html { scroll-padding-top: 80px; }");
  const keptClear = async () =>
    page
      .locator("html")
      .evaluate((shown) =>
        Number.parseFloat(getComputedStyle(shown).scrollPaddingTop),
      );
  // The host's own values may change with the size of the window.
  await page.setViewportSize({ width: 360, height: 640 });
  const bar = await boxOf(page.locator("provatia-player .top"));
  await expect
    .poll(keptClear)
    .toBeGreaterThanOrEqual(80 + bar.bottom - bar.top);
  await page.locator("provatia-player").evaluate((player) => {
    player.remove();
  });
  expect(await keptClear()).toBe(80);
});

/** player/shell#Pause on a small phone */
test("both notices of a pause in a test that closes for everyone are in sight on a small phone", async ({
  page,
}) => {
  await page.setViewportSize({ width: 375, height: 553 });
  const { attempt, candidateSessionToken } = await startAttemptOf(PLANETS, {
    endsInSeconds: 5000,
  });
  await openHostPage(page, candidateSessionToken);
  await untilBarsAreWatched(page);
  await suspendAttempt(attempt);
  for (const notice of ["suspended", "closes"]) {
    await expect(page.locator(`[data-notice="${notice}"]`)).toBeInViewport({
      ratio: 1,
    });
  }
  await resumeAttempt(attempt);
  await expect(page.locator('[data-notice="resumed"]')).toBeInViewport({
    ratio: 1,
  });
});

/** player/shell#Large text on a phone */
test("with text at 200%, the moves stand after the question once the bars would leave it less than half of the screen, the notices stay in sight, and what the candidate reads does not move", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 320, height: 640 });
  await openLongQuestion(page, LARGE_TEXT);
  await page.evaluate(() => {
    window.scrollTo(0, 600);
  });
  const choice = page.locator("input[data-choice-identifier]").first();
  const read = await boxOf(choice);
  const moved = await choice.evaluateHandle((shown) => {
    const places = new Set<number>();
    const look = () => {
      places.add(shown.getBoundingClientRect().top);
      requestAnimationFrame(look);
    };
    look();
    return places;
  });

  const notice = page.locator("[data-notice]");
  await context.setOffline(true);
  await answerUnseen(choice);
  // As much of it as there is room for, from its first line on.
  await expect(notice).toBeInViewport({ ratio: 0.5 });
  const above = await boxOf(page.locator("provatia-player .top"));
  const below = await boxOf(page.locator("provatia-player .bottom"));
  expect(above.top).toBe(0);
  expect(Math.min(below.top, 640) - above.bottom).toBeGreaterThanOrEqual(320);
  await context.setOffline(false);
  await expect(notice).toHaveCount(0, { timeout: 20_000 });
  expect(await moved.evaluate((places) => [...places])).toEqual([read.top]);

  await page.evaluate(() => {
    window.scrollTo(0, document.documentElement.scrollHeight);
  });
  await expect(page.locator('[part="next"]')).toBeInViewport({ ratio: 1 });
});

/** player/shell#Low window in the middle of a question */
for (const [width, height] of [
  [683, 330],
  [320, 256],
] as const) {
  test(`on a screen ${width} pixels wide and ${height} high, each notice that comes in the middle of an essay is in sight, and covers neither what is written nor more than its share`, async ({
    page,
    context,
    browserName,
  }) => {
    await page.setViewportSize({ width, height });
    const { attempt, candidateSessionToken } = await startEssay({
      endsInSeconds: 312,
    });
    await openHostPage(page, candidateSessionToken);
    const field = page.locator("provatia-extended-text-interaction textarea");
    await field.waitFor();
    await page.locator("[data-scrolls]").first().waitFor();
    await page.addStyleTag({ content: ROOM_AROUND });
    await field.evaluate((shown: HTMLTextAreaElement) => {
      shown.style.height = "80px";
    });
    await field.focus();
    await field.evaluate((shown) => {
      shown.scrollIntoView({ block: "end", behavior: "instant" });
    });
    const moves = page.locator('[part="next"]');
    await expect(moves).not.toBeInViewport();
    /** Waits for the notice `name`, and looks at the room it takes. */
    const expectInSight = async (name: string, share = 1 / 2, ratio = 1) => {
      const notice = page.locator(`[data-notice^="${name}"]`);
      await expect(notice).toBeInViewport({ ratio, timeout: 20_000 });
      const { top } = await boxOf(notice);
      expect(top).toBeGreaterThanOrEqual(Math.floor(height * (1 - share)));
      await expect
        .poll(async () => (await boxOf(field)).bottom)
        .toBeLessThanOrEqual(top);
      await expect(moves).not.toBeInViewport();
    };
    await expectInSight("time");
    await context.setOffline(true);
    await page.keyboard.type("Iron");
    // On the lower of the two, the font of the system may leave the last line of
    // this one and of the next no room.
    await expectInSight("connection", 1 / 2, 0.8);
    await context.setOffline(false);
    await expect(page.locator('[data-notice="connection"]')).toHaveCount(0, {
      timeout: 20_000,
    });
    await suspendAttempt(attempt);
    await expectInSight("suspended", 2 / 3, 0.7);
    await resumeAttempt(attempt);
    await expect(page.locator('[data-notice="suspended"]')).toHaveCount(0);

    // From the last control of the question on to the moves after it.
    await field.focus();
    // WebKit on macOS passes over buttons without the modifier.
    const tab =
      browserName === "webkit" && process.platform === "darwin"
        ? "Alt+Tab"
        : "Tab";
    await expect(async () => {
      await page.keyboard.press(tab);
      await expect(moves).toBeFocused({ timeout: 100 });
    }).toPass();
    await expect(moves).toBeInViewport({ ratio: 1 });
  });
}

/** player/shell#Moves reached with Tab in a low window */
test("each move that takes the focus by a key is in sight in a low window with large text", async ({
  page,
  browserName,
}) => {
  await page.setViewportSize({ width: 320, height: 256 });
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  await openHostPage(page, candidateSessionToken);
  await page.addStyleTag({ content: LARGE_TEXT });
  await page.locator(".bottom[data-scrolls]").waitFor();
  // WebKit on macOS passes over buttons without the modifier.
  const modifier =
    browserName === "webkit" && process.platform === "darwin" ? "Alt+" : "";
  await page.locator('[part="item"] input').last().focus();
  const controls = page.locator("provatia-player .bottom button:visible");
  const count = await controls.count();
  expect(count).toBeGreaterThan(1);
  for (const key of ["Tab", "Shift+Tab"]) {
    const reached = new Set<string>();
    for (let press = 0; press < count; press += 1) {
      await page.keyboard.press(`${modifier}${key}`);
      const control = controls.and(page.locator(":focus"));
      if ((await control.count()) === 1) {
        reached.add(await control.innerText());
        await expect(control).toBeInViewport({ ratio: 1 });
      }
    }
    expect(reached.size).toBeGreaterThan(1);
  }
});

/** player/shell#Room at its limit */
test("the moves leave their place once on a screen one pixel lower than twice the bars, and take it again on one as high", async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 1600 });
  await openLongQuestion(page, LARGE_TEXT);
  const together = await heightOfBars(page);
  // Higher than a phone on its side, where no bar stays in place.
  expect(2 * together).toBeGreaterThan(480);
  const places = await page
    .locator("provatia-player .bottom")
    .evaluateHandle((bar) => {
      const place = () =>
        bar.hasAttribute("data-scrolls") ? "scrolls" : "stays";
      const seen = [place()];
      const look = () => {
        if (place() !== seen.at(-1)) {
          seen.push(place());
        }
        requestAnimationFrame(look);
      };
      look();
      return seen;
    });
  for (const [height, seen] of [
    [2 * together, ["stays"]],
    [2 * together - 1, ["stays", "scrolls"]],
    [2 * together, ["stays", "scrolls", "stays"]],
  ] as const) {
    await page.setViewportSize({ width: 320, height });
    await expect.poll(() => places.evaluate((now) => [...now])).toEqual(seen);
    await untilDrawn(page);
    expect(await places.evaluate((now) => [...now])).toEqual(seen);
  }
});

test("what is typed at the end of an essay longer than the screen stays in sight", async ({
  page,
}) => {
  await openHostPage(page, (await startEssay()).candidateSessionToken);
  const field = page.locator("provatia-extended-text-interaction textarea");
  await field.waitFor();
  // As high as the candidate may draw it by its handle.
  await field.evaluate((shown: HTMLTextAreaElement) => {
    shown.style.height = "900px";
  });
  await field.focus();
  await page.keyboard.insertText("Iron.\n".repeat(80));
  await page.evaluate(() => {
    window.scrollTo(0, document.documentElement.scrollHeight);
  });
  const before = await scrolled(page);
  expect(before).toBeGreaterThan(0);
  await page.keyboard.press("a");
  await untilDrawn(page);
  expect(await scrolled(page)).toBe(before);
});
