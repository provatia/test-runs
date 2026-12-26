/** What the lookup page of score reports does with a number typed into it. */
import { expect, test } from "@playwright/test";
import { reach } from "@provatia/platform-testing/screen-check";
import { refusal } from "@provatia/platform-testing/stand-in";

import { REPORT_STRINGS } from "../../src/locales/report.ts";
import { answerWith, LOOKED_UP, OUTCOMES, REPORT } from "./stand-in.ts";

/**
 * platform/score-reports#Lookup page without a number
 * platform/score-reports#Lookup read by a screen reader
 * platform/score-reports#Number typed in lower case
 * platform/score-reports#Number of no report
 */
test("the lookup page asks for a number, shows with the keyboard alone whether the report of one typed in lower case and hyphens is issued and then its values, and nothing of it for a number of no report", async ({
  page,
}) => {
  const words = REPORT_STRINGS.en;
  await answerWith(page, {
    [`GET /v1/reports/${REPORT.number}`]: LOOKED_UP,
    "GET /v1/reports/AAAAAAAAAAAAAAAA": refusal(404, "not_found"),
  });
  const field = page.getByLabel(words.number);
  const description = page.locator("#description");
  const state = page.locator("#report [role=status]");
  const lookUp = async (typed: string) => {
    await reach(page, field);
    await page.keyboard.press("ControlOrMeta+A");
    await page.keyboard.type(typed);
    await page.keyboard.press("Enter");
  };
  await page.goto("/reports/");
  await expect(field).toHaveValue("");
  await expect(description).toHaveText(words.lookUp.description);
  // Check pressed with no number asks for one, and looks nothing up.
  await page.getByRole("button", { name: words.lookUp.check }).press("Enter");
  await expect(description).toHaveText(words.lookUp.empty);
  await expect(field).toHaveAttribute("aria-invalid", "true");

  await lookUp("7k3m-9qx2-t4hw-8rnc");
  await expect(state).toHaveText(words.lookUp.isIssued);
  await expect(page.locator("#report dt")).toHaveText([
    words.organization,
    words.examination,
    words.name,
    words.entryNumber,
    words.completed,
    ...OUTCOMES.map(({ label = "" }) => label),
  ]);

  await lookUp("AAAA-AAAA-AAAA-AAAA");
  await expect(description).toHaveText(words.lookUp.unknown);
  await expect(field).toHaveAttribute("aria-invalid", "true");
  await expect(state).toHaveText("");
  await expect(page.locator("#report dl")).toHaveCount(0);
});
