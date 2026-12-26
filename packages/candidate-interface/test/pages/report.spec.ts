import { readFileSync } from "node:fs";
import { expect } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";
import type {
  CandidateReport,
  ResultsOfEntry,
} from "@provatia/platform-client";
import { asStaff } from "@provatia/platform-testing/staff-session";

import { ENGLISH } from "../../src/locales/english.ts";
import { REPORT_STRINGS } from "../../src/locales/report.ts";
import { grouped } from "../../src/page/symbols.ts";
import { expectPage } from "../page.ts";
import {
  answerFirst,
  CANDIDATE_NAME,
  closeAndRelease,
  enterCode,
  publishedExamination,
  startAttempt,
  test,
} from "./support.ts";

const REPORT = REPORT_STRINGS.en;

/** The time zone of the candidate's browser. */
const ZONE = "Asia/Jakarta";

test.use({ timezoneId: ZONE });

/** How soon a report is issued (`specs/platform/score-reports` "Issuing a report"). */
const ISSUED_WITHIN_MILLISECONDS = 60_000;

/**
 * platform/score-reports#Report downloaded
 * platform/score-reports#Report looked up by its number
 */
test("a released result offers its score report, which downloads as a PDF document and whose address opens the report's lookup page", async ({
  page,
}) => {
  test.setTimeout(ISSUED_WITHIN_MILLISECONDS + 30_000);
  const examination = await publishedExamination("score", {
    score_reports: true,
  });
  await startAttempt(page, examination);
  await answerFirst(page);
  await endTest(page);
  await expectPage(page, ENGLISH.end.allSaved(ENGLISH.end.ended));
  await closeAndRelease(examination);
  const issued = async () => {
    const { data } = await asStaff<{
      readonly data: readonly ResultsOfEntry[];
    }>("GET", `/v1/examinations/${examination.id}/results`);
    return data[0]?.reports.find(({ state }) => state === "issued")?.number;
  };
  await expect
    .poll(issued, { timeout: ISSUED_WITHIN_MILLISECONDS })
    .toBeDefined();
  const number = (await issued()) ?? "";
  await enterCode(page, examination.accessCode);

  const opened = page.waitForResponse(/\/v1\/entry\/reports\//);
  await page.getByRole("button", { name: ENGLISH.result.report }).click();
  const report = (await (await opened).json()) as CandidateReport;
  await expectPage(page, REPORT.title);
  await expect(
    page.getByText(`${REPORT.number}: ${grouped(number)}`),
  ).toBeVisible();
  await expect(page.getByRole("img", { name: REPORT.qrCode })).toBeVisible();
  expect(report.page).toMatch(new RegExp(`/reports/${number}$`));
  expect(report.qr_code.split("#")[0]).toBe(report.page);

  // The assessment platform writes the document in its own words, in the
  // language of the page and its dates in the browser's time zone; the
  // tests of provatia-platform read its text.
  const document = new RegExp(`/v1/entry/reports/${number}/document$`);
  const asked = page.waitForRequest(document);
  const downloading = page.waitForEvent("download");
  await page.getByRole("button", { name: REPORT.download }).click();
  expect((await asked).postDataJSON()).toEqual({
    language: "en",
    time_zone: ZONE,
  });
  const download = await downloading;
  expect(download.suggestedFilename()).toBe(`${REPORT.file(number)}.pdf`);
  const pdf = readFileSync(await download.path());
  expect(pdf.subarray(0, 5).toString("latin1")).toBe("%PDF-");

  await page.goto(report.page);
  await expect(
    page.getByRole("status").filter({ hasText: REPORT.lookUp.isIssued }),
  ).toBeVisible();
  await expect(page.getByText(CANDIDATE_NAME)).toBeVisible();
});
