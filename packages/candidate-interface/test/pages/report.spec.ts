import { readFileSync } from "node:fs";
import { expect } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";
import type { ResultsOfEntry } from "@provatia/platform-client";
import {
  readReportDocument,
  verifies,
} from "@provatia/platform-testing/report-document";
import { asStaff } from "@provatia/platform-testing/staff-session";

import { ENGLISH } from "../../src/locales/english.ts";
import { REPORT_STRINGS } from "../../src/locales/report.ts";
import { NOT_FOUND_STRINGS } from "../../src/locales/not-found.ts";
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
 * platform/score-reports#Report verified offline
 * platform/score-reports#Report looked up by its number
 * platform/score-reports#Genuine report of a deleted examination
 */
test("a released result downloads its score report as a PDF document, whose QR code holds the address of the report's lookup page with a statement that the organisation's keys verify", async ({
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

  const asked = page.waitForRequest(
    new RegExp(`/v1/entry/reports/${number}/document$`),
  );
  const downloading = page.waitForEvent("download");
  await page.getByRole("button", { name: ENGLISH.result.report }).click();
  expect((await asked).postDataJSON()).toEqual({
    language: "en",
    time_zone: ZONE,
  });
  const download = await downloading;
  expect(download.suggestedFilename()).toBe(
    `${ENGLISH.result.reportFile(number)}.pdf`,
  );
  await expectPage(page, examination.title);

  const pages = readReportDocument(readFileSync(await download.path()));
  expect(pages).toHaveLength(1);
  const texts: readonly string[] = pages[0]?.texts ?? [];
  const qrCode = pages[0]?.qrCode ?? "";
  expect(texts).toContain(`${REPORT.number}: ${grouped(number)}`);
  expect(texts[texts.indexOf(REPORT.name) + 1]).toBe(CANDIDATE_NAME);
  const [address = "", statement = ""] = qrCode.split("#");
  expect(address).toMatch(new RegExp(`/reports/${number}$`));
  const keysAt = texts.at(-1)?.split(": ")[1] ?? "";
  const { keys } = (await (await page.request.get(keysAt)).json()) as {
    readonly keys: readonly JsonWebKey[];
  };
  expect(keys.map((key) => verifies(statement, key))).toEqual([true]);

  await page.goto(address);
  await expect(
    page.getByRole("status").filter({ hasText: REPORT.lookUp.isIssued }),
  ).toBeVisible();
  await expect(page.getByText(CANDIDATE_NAME)).toBeVisible();

  // The employer who scans it once the examination is deleted.
  await asStaff("DELETE", `/v1/examinations/${examination.id}`);
  const signed = page.getByRole("status").filter({
    hasText: NOT_FOUND_STRINGS.en.signed(),
  });
  await expect(async () => {
    await page.goto("about:blank");
    await page.goto(qrCode);
    await expect(signed).toBeVisible({ timeout: 2_000 });
  }).toPass({ timeout: 30_000 });
  await expect(page.getByText(CANDIDATE_NAME)).toBeVisible();
});
