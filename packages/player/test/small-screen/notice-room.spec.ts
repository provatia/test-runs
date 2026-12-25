/** The room that the notices leave to the controls of a small screen. */
import { expect, type Locator, test } from "@playwright/test";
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
          const by = edge === "top" ? box.top - 10 : box.bottom - 550;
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
  const before = await page.evaluate(() => window.scrollY);
  expect(before).toBeGreaterThan(0);
  await page.keyboard.press("a");
  await page.evaluate(
    () =>
      new Promise((drawn) => {
        requestAnimationFrame(() => requestAnimationFrame(drawn));
      }),
  );
  expect(await page.evaluate(() => window.scrollY)).toBe(before);
});
