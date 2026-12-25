/** Highlights and notes by touch on a small screen. */
import { expect, type Locator, test } from "@playwright/test";
import { openHostPage } from "@provatia/browser-testing/host-page";

import { startPlanetsAttempt } from "../started-attempts.ts";

/** The edges of `element` on the screen. */
async function edgesOf(element: Locator) {
  return element.evaluate((shown) => {
    const { left, top, right, bottom } = shown.getBoundingClientRect();
    return { left, top, right, bottom };
  });
}

test.use({ hasTouch: true });

/** A PNP document that turns notes on. */
const NOTES =
  '<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><note-taking-on-screen/><activate-at-initialization-set><note-taking-on-screen/></activate-at-initialization-set></access-for-all-pnp>';

test("text selected on a small screen is highlighted with a tap, and its note opens within the width, its field in sight between the bars", async ({
  page,
}) => {
  const { candidateSessionToken } = await startPlanetsAttempt(
    "highlights-touch",
    NOTES,
  );
  await openHostPage(page, candidateSessionToken);
  await page
    .getByText("Which planet is known as the red planet?")
    .click({ clickCount: 3 });
  await page.getByRole("button", { name: "Highlight", exact: true }).tap();
  const highlight = page.locator("mark[data-provatia-highlight]");
  await expect(highlight).toHaveText([
    "Which planet is known as the red planet?",
  ]);
  await page
    .getByRole("button", {
      name: "Highlight “Which planet is known as the red planet?”",
    })
    .tap();
  const note = page.getByRole("textbox", { name: "Note" });
  await expect(note).toBeFocused();
  // Read before the note is written, which scrolls to its field.
  const [panel, field, top, bottom] = await Promise.all(
    [
      page.locator('[part="highlight"]'),
      note,
      page.locator("provatia-player .top"),
      page.locator("provatia-player .bottom"),
    ].map(edgesOf),
  );
  expect(panel?.left).toBeGreaterThanOrEqual(0);
  expect(panel?.right).toBeLessThanOrEqual(page.viewportSize()?.width ?? 0);
  expect(field?.top).toBeGreaterThanOrEqual(top?.bottom ?? NaN);
  expect(field?.bottom).toBeLessThanOrEqual(bottom?.top ?? NaN);
  await note.fill("Mars");
  await page.getByRole("button", { name: "Close" }).tap();
  await expect(
    page.getByRole("button", {
      name: "Highlight “Which planet is known as the red planet?”, with a note",
    }),
  ).toBeVisible();
});
