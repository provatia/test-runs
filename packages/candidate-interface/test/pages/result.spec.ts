import { expect } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";

import { ENGLISH } from "../../src/locales/english.ts";
import { expectPage } from "../page.ts";
import {
  answerFirst,
  CANDIDATE_NAME,
  enterCode,
  pressStart,
  publishedExamination,
  refuseOpening,
  test,
} from "./support.ts";

/**
 * platform/candidate-interface#Answers of the first attempt before the second
 * platform/candidate-interface#Review that the kernel refuses to open
 */
test("a candidate with attempts left opens the answers of the first from the start page, comes back to it, and starts the second", async ({
  page,
}) => {
  const examination = await publishedExamination("score_and_responses", {
    admitted_by: "automatic",
    attempt_limit: 2,
    results_released: "at_completion",
  });
  await enterCode(page, examination.accessCode);
  await pressStart(page);
  await answerFirst(page);
  await endTest(page);
  await expect(page.locator(".score")).toHaveText(/^\s*1\s+of 12\s*$/);

  await enterCode(page, examination.accessCode);
  await expectPage(page, ENGLISH.start.heading(CANDIDATE_NAME));
  const start = page.getByRole("button", { name: ENGLISH.start.start });
  await expect(start).toBeVisible();
  const review = page.getByRole("button", { name: ENGLISH.result.review });
  const open = await refuseOpening(page);
  await review.click();
  await expect(page.getByText(ENGLISH.result.unavailable)).toBeVisible();
  await open();
  await review.click();
  await expectPage(page, ENGLISH.review.title);
  await expect(
    page.locator("provatia-review").getByRole("radio", { name: "Two" }),
  ).toBeChecked();
  const back = page.getByRole("button", { name: ENGLISH.review.toResult });
  await back.click();
  await expectPage(page, ENGLISH.start.heading(CANDIDATE_NAME));

  await start.click();
  await expect(page.locator("provatia-item [part=body]")).toBeVisible();
  await expect(page.getByRole("radio", { name: "Two" })).not.toBeChecked();
});
