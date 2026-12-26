/** The headings of a table of statements, below the bar of the player. */
import { expect, test } from "@playwright/test";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import { openHostPage } from "@provatia/player-testing/host-page";

/** Thirty statements in a table. */
const STATEMENTS = `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" adaptive="false" time-dependent="false"><qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="directedPair"/><qti-item-body><qti-match-interaction class="qti-match-tabular" response-identifier="RESPONSE" max-associations="0"><qti-simple-match-set>${Array.from(
  { length: 30 },
  (_, moon) =>
    `<qti-simple-associable-choice identifier="S${String(moon)}" match-max="1">Moon ${String(moon)} is of ice.</qti-simple-associable-choice>`,
).join(
  "",
)}</qti-simple-match-set><qti-simple-match-set><qti-simple-associable-choice identifier="T" match-max="0">True</qti-simple-associable-choice><qti-simple-associable-choice identifier="F" match-max="0">False</qti-simple-associable-choice></qti-simple-match-set></qti-match-interaction></qti-item-body></qti-assessment-item>`;

/** player/rendering#Headings of a table longer than the screen */
test("the headings of a table longer than the screen stay below the player's bar, and cover no control that takes the focus", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  // The kernel's own item, with the statements in place of its question.
  await page.route("**/item", async (route) => {
    const response = await route.fetch();
    const view = (await response.json()) as object;
    await route.fulfill({ response, json: { ...view, markup: STATEMENTS } });
  });
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  await openHostPage(page, candidateSessionToken);
  const answers = page.locator('[role="radio"][data-pair$=" T"]');
  await expect(answers).toHaveCount(30);
  const edge = (selector: string, side: "top" | "bottom") =>
    page
      .locator(selector)
      .first()
      .evaluate(
        (shown, side) => Math.round(shown.getBoundingClientRect()[side]),
        side,
      );

  await answers.last().focus();
  await expect
    .poll(async () => edge(".heading", "top"))
    .toBe(await edge("provatia-player .top", "bottom"));
  for (let row = 28; row >= 0; row -= 1) {
    const answer = answers.nth(row);
    // WebKit on a Mac passes over a button by Tab, unless its user has it not.
    await answer.focus();
    await expect
      .poll(async () => {
        const { top } = await answer.evaluate((shown) =>
          shown.getBoundingClientRect(),
        );
        return top - (await edge(".heading", "bottom"));
      })
      .toBeGreaterThanOrEqual(0);
  }
});
