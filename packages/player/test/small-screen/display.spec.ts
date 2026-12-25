/** The room that "Display" leaves to the question beside it. */
import { expect, type Page, test } from "@playwright/test";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import { openHostPage } from "@provatia/player-testing/host-page";

/**
 * Opens "Display" with all that it can offer, on a screen of `width` by
 * `height`: six sizes, six colours, and two fonts.
 */
async function openDisplay(page: Page, width: number, height: number) {
  await page.setViewportSize({ width, height });
  const { candidateSessionToken } = await startAttemptOf(PLANETS, {
    pnpDocument: pnpDocument(
      "<magnification/><text-appearance><background-color>#FFE4C4</background-color><letter-spacing>2</letter-spacing></text-appearance><activate-as-option-set><magnification/><text-appearance/></activate-as-option-set>",
    ),
  });
  await openHostPage(page, candidateSessionToken);
  const display = page.locator("provatia-display");
  await display.locator('[part="open"]').click();
  await expect(display.locator("label")).toHaveCount(14);
  return display;
}

/** player/accessibility#Display on a phone held sideways */
test("each choice comes into sight on a phone held sideways, with the question beside it", async ({
  page,
}) => {
  const display = await openDisplay(page, 640, 320);
  for (const choice of await display.locator("label").all()) {
    await choice.scrollIntoViewIfNeeded();
    // The browser scrolls by whole pixels, and a choice may end between two.
    await expect(choice).toBeInViewport({ ratio: 0.99 });
  }
  const panel = await display.locator("dialog").boundingBox();
  const item = await page.locator("provatia-item").boundingBox();
  if (panel === null || item === null) {
    throw new Error("the player shows neither the choices nor the question");
  }
  const beside = item.x + item.width - (panel.x + panel.width);
  expect(beside).toBeGreaterThan(item.width / 2);
  await page.keyboard.press("Escape");
  await expect(display.locator('[part="open"]')).toBeFocused();
});

/** player/accessibility#Display on a laptop */
test("the choices stand clear of the question on a laptop", async ({
  page,
}) => {
  const display = await openDisplay(page, 1280, 800);
  const panel = await display.locator("dialog").boundingBox();
  const text = await page.locator('provatia-item [part="body"]').boundingBox();
  if (panel === null || text === null) {
    throw new Error("the player shows neither the choices nor the question");
  }
  expect(text.x - (panel.x + panel.width)).toBeGreaterThanOrEqual(16);
});
