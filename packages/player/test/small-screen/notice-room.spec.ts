/** The room that the notices leave to the controls of a small screen. */
import { expect, type Locator, type Page, test } from "@playwright/test";
import { startAttemptOf } from "@provatia/kernel-testing/management";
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

/** Has frames come late by `milliseconds`, as on a busy device. */
function delayFrames(milliseconds: number): void {
  const frame = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (callback) =>
    frame((time) => setTimeout(callback, milliseconds, time));
}

/** Waits for a frame, after what the player does in it. */
async function frameOf(page: Page): Promise<void> {
  await page.evaluate(
    () =>
      new Promise((drawn) => {
        requestAnimationFrame(drawn);
      }),
  );
}

/** How far the page is scrolled, in pixels. */
async function scrolled(page: Page): Promise<number> {
  return page.evaluate(() => window.scrollY);
}

/**
 * Opens a question many screens long, whose frames come after the next key and
 * after the scroll that one begins.
 */
async function openLongQuestion(
  page: Page,
  candidateSessionToken: string,
): Promise<void> {
  // What keeps the bars from hiding the question loads after it.
  const bars = page.waitForResponse("**/bars-*.js");
  await page.addInitScript(delayFrames, 500);
  await openHostPage(page, candidateSessionToken);
  await (await bars).finished();
  await page.addStyleTag({
    content: "provatia-player::part(item) { padding-block-end: 3000px; }",
  });
  await frameOf(page);
}

/**
 * Presses Page Down; how far the page has gone, in pixels, once it rests. A
 * browser may scroll smoothly, and Chromium 159 loses a key that comes as such
 * a scroll ends.
 */
async function pageDown(page: Page): Promise<number> {
  const from = await scrolled(page);
  await page.keyboard.press("PageDown");
  await frameOf(page);
  let reading = from;
  await expect
    .poll(async () => {
      const before = reading;
      reading = await scrolled(page);
      return reading === before;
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

for (const [scrolled, style] of [
  ["the page", ""],
  [
    "a box of the host's",
    "html, body { height: 100%; margin: 0; } html { overflow: hidden; } body { overflow: auto; }",
  ],
] as const) {
  /** player/shell#Focus under a notice */
  test(`a control of a question longer than the screen that takes the focus lies under neither the notice, the moves, nor the save state, where ${scrolled} scrolls`, async ({
    page,
  }) => {
    await page.addInitScript(delayFrames, 100);
    // High enough for both bars to stay in place with the notice.
    await page.setViewportSize({ width: 320, height: 800 });
    const { candidateSessionToken } = await startAttemptOf(PLANETS);
    await openHostPage(page, candidateSessionToken);
    const choices = page.locator("input[data-choice-identifier]");
    await choices.first().waitFor();
    // Room above and below the choices, to scroll each of them anywhere.
    await page.addStyleTag({
      content: `${style} provatia-player { --provatia-semantic-space-gap-section: 400px; }`,
    });
    await page.route("**/moves", (route) => route.abort());
    await page.locator('[part="next"]').focus();
    await page.keyboard.press("Enter");
    await expect(page.locator("[data-notice]")).toBeVisible();

    const top = page.locator("provatia-player .top");
    const bottom = page.locator("provatia-player .bottom");
    await expect(bottom).toHaveCSS("position", "sticky");
    await choices.first().focus();
    for (const [key, name] of [
      ["ArrowDown", "ChoiceB"],
      ["ArrowDown", "ChoiceC"],
      ["ArrowUp", "ChoiceB"],
      ["ArrowUp", "ChoiceA"],
    ] as const) {
      const choice = page.locator(`input[data-choice-identifier="${name}"]`);
      const before = key === "ArrowDown" ? "ArrowUp" : "ArrowDown";
      for (const covered of ["top", "bottom"] as const) {
        // On the screen, so that the browser scrolls nothing, under a bar.
        await choice.evaluate((input, edge) => {
          const box = input.getBoundingClientRect();
          const by =
            edge === "top" ? box.top - 10 : box.bottom - innerHeight + 10;
          const { body, documentElement } = document;
          const scroller =
            getComputedStyle(body).overflowY === "auto"
              ? body
              : documentElement;
          scroller.scrollBy({ top: by, behavior: "instant" });
        }, covered);
        await page.keyboard.press(key);
        await expect(choice).toBeFocused();
        await expect
          .poll(
            async () => {
              const box = await boxOf(choice);
              return (
                box.top >= (await boxOf(top)).bottom &&
                box.bottom <= (await boxOf(bottom)).top
              );
            },
            { message: `${name}, under the ${covered}`, timeout: 2000 },
          )
          .toBe(true);
        if (covered === "top") {
          await page.keyboard.press(before);
        }
      }
    }
  });
}

/** player/shell#Question read with the keyboard */
test("a question longer than the screen goes on by as much with each Page Down, the first pressed as an arrow key moves the focus to a choice under the moves, and stays there as a notice comes and goes", async ({
  page,
  context,
}) => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  await openLongQuestion(page, candidateSessionToken);
  const choices = page.locator("input[data-choice-identifier]");
  await choices.nth(1).evaluate((next) => {
    const { bottom } = next.getBoundingClientRect();
    window.scrollBy({ top: bottom - innerHeight + 10, behavior: "instant" });
  });
  await choices.first().focus();
  await page.keyboard.press("ArrowDown");
  const step = await pageDown(page);
  expect(step).toBeGreaterThan(400);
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

/** player/shell#Question read with the keyboard */
test("a question longer than the screen goes on by as much with each Page Down, the first pressed as the focus comes to the field of an essay", async ({
  page,
}) => {
  await openLongQuestion(page, await startEssay());
  const field = page.locator("provatia-extended-text-interaction textarea");
  await field.evaluate((shown) => {
    shown.scrollIntoView({ block: "center", behavior: "instant" });
  });
  await field.focus();
  const step = await pageDown(page);
  expect(step).toBeGreaterThan(400);
  expect(await pageDown(page)).toBe(step);
});

/** Opens a question longer than the screen, with the page's text at 200%. */
async function openWithLargeText(page: Page): Promise<void> {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  await openHostPage(page, candidateSessionToken);
  await page.locator("input[data-choice-identifier]").first().waitFor();
  await page.addStyleTag({
    content:
      "html { font-size: 200%; } body { margin: 0; } provatia-player::part(item) { padding-block-end: 3000px; }",
  });
}

/** player/shell#Large text on a phone */
test("with text at 200%, the notices stand after the question once they would leave it less than half of the screen, and what the candidate reads does not move", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 320, height: 640 });
  await openWithLargeText(page);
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
  await expect(notice).toBeVisible();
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

/** player/shell#Room at its limit */
test("the lower bar leaves its place once on a screen one pixel lower than twice the bars, and takes it again on one as high", async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 1600 });
  await openWithLargeText(page);
  const together = await page
    .locator("provatia-player")
    .locator(".top, .bottom")
    .evaluateAll((bars: HTMLElement[]) =>
      bars.reduce((sum, bar) => sum + bar.offsetHeight, 0),
    );
  // Higher than a phone on its side, where no bar stays in place.
  expect(2 * together).toBeGreaterThan(480);
  const places = await page
    .locator("provatia-player .bottom")
    .evaluateHandle((bar) => {
      const seen = [getComputedStyle(bar).position];
      const look = () => {
        const { position } = getComputedStyle(bar);
        if (position !== seen.at(-1)) {
          seen.push(position);
        }
        requestAnimationFrame(look);
      };
      look();
      return seen;
    });
  for (const [height, seen] of [
    [2 * together, ["sticky"]],
    [2 * together - 1, ["sticky", "static"]],
    [2 * together, ["sticky", "static", "sticky"]],
  ] as const) {
    await page.setViewportSize({ width: 320, height });
    await expect.poll(() => places.evaluate((now) => [...now])).toEqual(seen);
    // Time for a second change, which there is none of.
    await page.waitForTimeout(200);
    expect(await places.evaluate((now) => [...now])).toEqual(seen);
  }
});

test("what is typed at the end of an essay longer than the screen stays in sight", async ({
  page,
}) => {
  await openHostPage(page, await startEssay());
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
  await page.evaluate(
    () =>
      new Promise((drawn) => {
        requestAnimationFrame(() => requestAnimationFrame(drawn));
      }),
  );
  expect(await scrolled(page)).toBe(before);
});
