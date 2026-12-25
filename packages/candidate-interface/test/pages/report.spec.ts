import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { endTest } from "@provatia/browser-testing/end-test";
import type {
  CandidateReport,
  ReportDocumentRequest,
  ResultsOfEntry,
} from "@provatia/platform-client";
import { checkScreen, reach } from "@provatia/platform-testing/screen-check";
import { asStaff } from "@provatia/platform-testing/staff-session";

import { ENGLISH } from "../../src/locales/english.ts";
import { INDONESIAN } from "../../src/locales/indonesian.ts";
import { REPORT_STRINGS } from "../../src/locales/report.ts";
import {
  CANDIDATE_NAME,
  closeAndRelease,
  enterCode,
  entryOf,
  expectPage,
  grouped,
  publishedExamination,
  type PublishedExamination,
  startAttempt,
  terminate,
  test,
} from "./support.ts";

/** The English strings of the pages and of the reports. */
const { strings: STRINGS } = ENGLISH;
const REPORT = REPORT_STRINGS.en;

/** The path under which the assessment platform shows each report. */
const REPORTS = "/reports/";

/** The time zone of the browser of every test. */
const ZONE = "Asia/Jakarta";

// A viewport that holds the whole report, as axe-core leaves undecided the
// contrast of text that its bottom edge cuts.
test.use({ timezoneId: ZONE, viewport: { width: 1280, height: 1600 } });

/**
 * The date of `instant`, or with `timeStyle` its time too, in `ZONE` as the
 * pages write it in `language`, the zone named beside it.
 */
function inZone(
  instant: string,
  language: string,
  timeStyle?: "short",
): string {
  const shown = new Intl.DateTimeFormat(language, {
    dateStyle: "long",
    ...(timeStyle === undefined ? {} : { timeStyle, hourCycle: "h23" }),
    timeZone: ZONE,
  }).format(new Date(instant));
  return `${shown} (${ZONE})`;
}

/** The dates and times a report shows, as the pages write them. */
function timesOf(
  {
    completed_at: completed,
    issued_at: issued,
  }: { readonly completed_at: string; readonly issued_at: string },
  language: string,
): string[] {
  return [inZone(completed, language), inZone(issued, language, "short")];
}

/**
 * An examination whose results are issued as score reports, in which the
 * candidate of `page` has answered the first item rightly, also the essay
 * where `isEssayWritten`, and ended.
 */
async function examinationTaken(
  page: Page,
  {
    isEssayWritten = false,
    ...differences
  }: {
    readonly isEssayWritten?: boolean;
    readonly resultsReleased?: "at_completion";
  } = {},
): Promise<PublishedExamination> {
  const examination = await publishedExamination("score", {
    scoreReports: true,
    ...differences,
  });
  await startAttempt(page, examination);
  await page.getByRole("radio", { name: "Two" }).click();
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
  if (isEssayWritten) {
    await page.locator('[part="next"]').click();
    await page.locator('[part="next"]').click();
    await page
      .getByRole("textbox", { name: "Why is Mars red?" })
      .fill("Iron oxide in its dust");
    await expect(page.getByText("Saved", { exact: true })).toBeVisible();
  }
  await endTest(page);
  await expectPage(page, STRINGS.end.allSaved(STRINGS.end.ended));
  return examination;
}

/**
 * The number of the report issued for the entry of `examination`, once the
 * assessment platform has issued it, within the 60 seconds of
 * `specs/platform/score-reports` "Issuing a report".
 */
async function issuedReport(
  examination: PublishedExamination,
): Promise<string> {
  const issued = async () => {
    const { data } = await asStaff<{
      readonly data: readonly ResultsOfEntry[];
    }>("GET", `/v1/examinations/${examination.id}/results`);
    return data[0]?.reports.find(({ state }) => state === "issued")?.number;
  };
  await expect.poll(issued, { timeout: 60_000 }).toBeDefined();
  return (await issued()) ?? "";
}

/** The report the page of the candidate of `page` opens, as it opens. */
async function openReport(page: Page): Promise<CandidateReport> {
  const answer = page.waitForResponse(/\/v1\/entry\/reports\//);
  await page.getByRole("button", { name: STRINGS.result.report }).click();
  return (await (await answer).json()) as CandidateReport;
}

/**
 * Looks up `typed` on the lookup page of `page`, whose label is `words`',
 * with the keyboard alone, and answers what the assessment platform
 * answers.
 */
async function lookUp(
  page: Page,
  typed: string,
  words: typeof REPORT = REPORT,
): Promise<unknown> {
  const answer = page.waitForResponse(/\/v1\/reports\//);
  await reach(page, page.getByLabel(words.number));
  await page.keyboard.press("ControlOrMeta+A");
  await page.keyboard.type(typed);
  await page.keyboard.press("Enter");
  return (await answer).json();
}

/** The words of `sentence`, a string of one argument, before it. */
function opening(sentence: (argument: string) => string): string {
  return sentence("\n").split("\n")[0] ?? "";
}

/**
 * platform/score-reports#Report downloaded
 * platform/score-reports#Report looked up by its number
 */
test("a released result offers its score report, which prints on a page and downloads as a PDF document whose address opens the report's lookup page", async ({
  page,
}) => {
  const examination = await examinationTaken(page);
  await closeAndRelease(examination);
  const number = await issuedReport(examination);
  await enterCode(page, examination.accessCode);
  await expectPage(page, examination.title);

  const report = await openReport(page);
  expect(report.number).toBe(number);
  await expectPage(page, REPORT.title);
  await expect(
    page.getByText(`${REPORT.number}: ${grouped(number)}`),
  ).toBeVisible();
  await expect(page.getByRole("img", { name: REPORT.qrCode })).toBeVisible();
  await checkScreen(page, { pages: STRINGS, report: REPORT }, [
    examination.title,
    CANDIDATE_NAME,
    examination.reference,
    report.organization_name,
    String(report.entry_number),
    grouped(number),
    ...timesOf(report, "en"),
    "1",
    report.page,
    report.keys,
  ]);
  expect(report.page).toMatch(new RegExp(`${REPORTS}${number}$`));
  expect(report.qr_code.split("#")[0]).toBe(report.page);

  // The assessment platform writes the document in its own words, in the
  // language of the page and its dates in the browser's time zone; the
  // tests of provatia-platform read its text.
  const document = new RegExp(`/v1/entry/reports/${number}/document$`);
  const asked = page.waitForRequest(document);
  const downloading = page.waitForEvent("download");
  await page.getByRole("button", { name: REPORT.download }).click();
  const printed = (await asked).postDataJSON() as ReportDocumentRequest;
  const download = await downloading;
  expect(download.suggestedFilename()).toBe(`${REPORT.file(number)}.pdf`);
  const pdf = readFileSync(await download.path());
  expect(pdf.subarray(0, 5).toString("latin1")).toBe("%PDF-");
  expect(printed).toEqual({ language: "en", time_zone: ZONE });

  // A document that is not downloaded is said to be so.
  await page.route(document, (route) => route.abort());
  await page.getByRole("button", { name: REPORT.download }).click();
  await expect(page.locator(".provatia-notice")).toHaveText(
    REPORT.downloadFailed,
  );
  await page.unroute(document);

  await page.getByRole("button", { name: STRINGS.review.toResult }).click();
  await expectPage(page, examination.title);
  await page.goto(report.page);
  await expect(
    page.getByRole("status").filter({ hasText: REPORT.lookUp.isIssued }),
  ).toBeVisible();
  await expect(page.getByText(CANDIDATE_NAME)).toBeVisible();
});

/**
 * platform/score-reports#Lookup read by a screen reader
 * platform/score-reports#Number typed in lower case
 * platform/score-reports#Number of no report
 * platform/score-reports#What the lookup never holds
 */
test("a number typed with the keyboard, in lower case and hyphens, shows whether its report is issued and then each outcome; one of no report says so", async ({
  page,
}) => {
  const examination = await examinationTaken(page);
  await closeAndRelease(examination);
  const number = await issuedReport(examination);
  // The page opens at a number's address, as its field takes another.
  await page.goto(`${REPORTS}${number}`);
  await expect(page.locator("#report [role=status]")).toHaveText(
    REPORT.lookUp.isIssued,
  );

  const found = (await lookUp(
    page,
    number.toLowerCase().replace(/.{4}(?=.)/g, "$&-"),
  )) as {
    readonly organization_name: string;
    readonly completed_at: string;
    readonly issued_at: string;
  };

  const state = page.locator("#report [role=status]");
  await expect(state).toHaveText(REPORT.lookUp.isIssued);
  await expect(page.locator("#report dt")).toHaveText([
    REPORT.organization,
    REPORT.examination,
    REPORT.name,
    REPORT.entryNumber,
    REPORT.completed,
    STRINGS.result.score,
  ]);
  await expect(page.locator("#report dd").last()).toHaveText("1 of 12");
  for (const written of await page.locator("#report dd span").all()) {
    await expect(written).toHaveAttribute("lang", "");
  }
  await expect(page.getByText(examination.reference)).toHaveCount(0);
  const { entry_number: entryNumber } = await entryOf(examination);
  await checkScreen(page, { pages: STRINGS, report: REPORT }, [
    examination.title,
    CANDIDATE_NAME,
    String(entryNumber),
    found.organization_name,
    ...timesOf(found, "en"),
    "1",
  ]);

  await lookUp(page, "AAAA-AAAA-AAAA-AAAA");
  await expect(page.locator("#description")).toHaveText(REPORT.lookUp.unknown);
  await expect(page.getByLabel(REPORT.number)).toHaveAttribute(
    "aria-invalid",
    "true",
  );
  await expect(state).toHaveText("");
  await expect(page.getByText(CANDIDATE_NAME)).toHaveCount(0);
});

/** platform/score-reports#Lookup page without a number */
test("the lookup page opened without a number asks for one at Check, takes one typed with the keyboard, and shows its report", async ({
  page,
}) => {
  const examination = await examinationTaken(page);
  await closeAndRelease(examination);
  const number = await issuedReport(examination);

  await page.goto(REPORTS);

  await expectPage(page, REPORT.lookUp.title);
  await expect(page.getByLabel(REPORT.number)).toHaveValue("");
  await expect(page.locator("#description")).toHaveText(
    REPORT.lookUp.description,
  );
  await checkScreen(page, { pages: STRINGS, report: REPORT });
  // Check pressed with no number asks for one, and looks nothing up.
  await page.getByRole("button", { name: REPORT.lookUp.check }).press("Enter");
  await expect(page.locator("#description")).toHaveText(REPORT.lookUp.empty);
  await expect(page.getByLabel(REPORT.number)).toHaveAttribute(
    "aria-invalid",
    "true",
  );
  await lookUp(page, number);
  await expect(page.locator("#report [role=status]")).toHaveText(
    REPORT.lookUp.isIssued,
  );
  await expect(page.getByText(CANDIDATE_NAME)).toBeVisible();
});

/** platform/score-reports#Withdrawn report */
test("a report withdrawn after its examination's title is corrected shows since when, and no outcome and no name", async ({
  page,
}) => {
  const examination = await examinationTaken(page);
  await closeAndRelease(examination);
  const number = await issuedReport(examination);
  await asStaff("PATCH", `/v1/examinations/${examination.id}`, {
    title: `${examination.title}, corrected`,
  });
  await expect
    .poll(
      async () =>
        (
          await asStaff<{ readonly data: readonly ResultsOfEntry[] }>(
            "GET",
            `/v1/examinations/${examination.id}/results`,
          )
        ).data[0]?.reports.find((report) => report.number === number)?.state,
      { timeout: 60_000 },
    )
    .toBe("withdrawn");

  await page.goto(`${REPORTS}${number}`);

  await expect(page.locator("#report [role=status]")).toContainText(
    opening(REPORT.lookUp.withdrawn),
  );
  await expect(page.locator("#report dl")).toHaveCount(0);
  await expect(page.getByText(CANDIDATE_NAME)).toHaveCount(0);
});

/**
 * platform/score-reports#Lookup in Indonesian
 * platform/score-reports#Number of no report
 */
test.describe("with a browser that prefers Indonesian", () => {
  test.use({ locale: "id-ID" });

  test("the lookup page is in Indonesian, the title in a language not stated, and says when a QR code printed before a revocation no longer verifies", async ({
    page,
    browser,
  }) => {
    // The candidate takes it in English, as the code is typed in its words.
    const candidate = await browser.newPage({ locale: "en-GB" });
    const examination = await examinationTaken(candidate);
    await candidate.close();
    await closeAndRelease(examination);
    const number = await issuedReport(examination);
    // Signed again only by a command an operator runs, which this suite
    // does not: the answer gains the time it would hold.
    let found = { organization_name: "", completed_at: "", issued_at: "" };
    await page.route(`**/v1/reports/${number}`, async (route) => {
      const answer = await route.fetch();
      found = (await answer.json()) as typeof found;
      await route.fulfill({
        response: answer,
        json: { ...found, signed_again_at: "2027-02-03T10:00:00Z" },
      });
    });

    await page.goto(`${REPORTS}${number}`);

    const words = REPORT_STRINGS.id;
    await expect(page.locator("#report [role=status]")).toHaveText(
      words.lookUp.isIssued,
    );
    await expect(page.locator("html")).toHaveAttribute("lang", "id");
    await expect(page.getByText(examination.title)).toHaveAttribute("lang", "");
    await expect(page.getByText(CANDIDATE_NAME)).toHaveAttribute("lang", "");
    await expect(page.locator(".provatia-notice")).toContainText(
      opening(words.lookUp.signedAgain),
    );
    const { entry_number: entryNumber } = await entryOf(examination);
    await checkScreen(page, { pages: INDONESIAN.strings, report: words }, [
      examination.title,
      CANDIDATE_NAME,
      String(entryNumber),
      found.organization_name,
      ...timesOf(found, "id"),
      "1",
    ]);

    await lookUp(page, "AAAA-AAAA-AAAA-AAAA", words);
    await expect(page.locator("#description")).toHaveText(words.lookUp.unknown);
  });
});

/** platform/score-reports#Terminated attempt */
test("a result of a terminated attempt offers no report, and says why", async ({
  page,
}) => {
  const examination = await publishedExamination("score", {
    scoreReports: true,
  });
  await startAttempt(page, examination);
  await expect(page.locator("provatia-player")).toBeVisible();
  await terminate(examination);
  // The end page discards the entry token.
  await expect(page.getByRole("heading", { level: 1 })).toContainText(
    STRINGS.end.terminated,
  );
  await closeAndRelease(examination);

  await enterCode(page, examination.accessCode);

  await expectPage(page, examination.title);
  await expect(page.getByText(STRINGS.result.noReport)).toBeVisible();
  await expect(
    page.getByRole("button", { name: STRINGS.result.report }),
  ).toHaveCount(0);
});

/** platform/score-reports#Result before its report */
test("a released result that awaits a mark offers no report, and says that one is issued once it is final", async ({
  page,
}) => {
  const examination = await examinationTaken(page, {
    isEssayWritten: true,
    resultsReleased: "at_completion",
  });

  // The end page shows the result, whose entry token the tab then no
  // longer keeps, and the same code shows it again before the close.
  await expect(page.locator(".total")).toBeVisible();
  await enterCode(page, examination.accessCode);

  await expectPage(page, examination.title);
  await expect(page.getByText(STRINGS.result.awaitingMarks)).toBeVisible();
  await expect(page.getByText(STRINGS.result.reportPending)).toBeVisible();
  await expect(
    page.getByRole("button", { name: STRINGS.result.report }),
  ).toHaveCount(0);
});
