/**
 * The runs in a browser of the demands on results that several testing
 * programmes make alike: the public score board of an examination, and the
 * score report of a result, which its candidate downloads and anyone looks
 * up and verifies.
 */
import { type Browser, expect, type Page } from "@playwright/test";
import { ENGLISH as EXAMINATIONS } from "@provatia/staff-interface/strings/examinations";
import {
  readReportDocument,
  verifies,
} from "@provatia/platform-testing/report-document";
import { readFileSync } from "node:fs";

import { enterCode } from "../../steps/candidate.ts";
import { newPage, publishExamination } from "../../steps/simulation.ts";
import {
  closeExamination,
  confirm,
  giveNeeded,
  press,
  releaseOnceScored,
} from "../../steps/staff.ts";
import { entriesOf } from "./delivery.ts";
import type { Runs } from "./runs.ts";

/** The score board as anyone opened it, and the rows it showed then. */
export interface OpenedBoard {
  readonly board: Page;
  readonly atOpening: readonly string[];
}

/** The rows of the entries of the board on `board`. */
function entryRows(board: Page) {
  return board.getByRole("row").filter({ has: board.getByRole("rowheader") });
}

/**
 * Opens the score board of the examination `id` in a browser context of
 * its own, as anyone with its address does.
 */
export async function openScoreBoard(
  browser: Browser,
  id: string,
): Promise<OpenedBoard> {
  const board = await newPage(browser);
  await board.goto(`/candidate/board.html#${id}`);
  // The title and the rows come in one answer. A board that does not open has
  // no row, which fails the run that reads it.
  await board
    .getByRole("heading", { level: 1 })
    .waitFor()
    .catch(() => undefined);
  return { board, atOpening: await entryRows(board).allInnerTexts() };
}

/**
 * The run "score board", once the examination is closed: the board opened
 * as `opened` showed `releasedAtOpening` rows, none of an attempt then in
 * progress; it heads the entry number with each outcome of `columns`, by
 * its label and maximum; within 15 seconds and without a reload it shows
 * the values of `rows`, one row of each released entry, and that the
 * examination is closed; and it names none of
 * `candidates`, by name or reference.
 */
export async function scoreBoardRun(
  runs: Runs,
  { board, atOpening }: OpenedBoard,
  {
    releasedAtOpening,
    columns,
    rows,
    candidates,
  }: {
    readonly releasedAtOpening: number;
    readonly columns: readonly (readonly [string, number])[];
    readonly rows: readonly (readonly string[])[];
    readonly candidates: readonly {
      readonly name: string;
      readonly reference: string;
    }[];
  },
): Promise<void> {
  await runs.run("score board", async () => {
    expect(atOpening).toHaveLength(releasedAtOpening);
    await expect(board.getByRole("columnheader")).toHaveText([
      "Entry number",
      ...columns.map(([label, maximum]) => `${label} of ${String(maximum)}`),
    ]);
    const shown = entryRows(board);
    await expect(shown).toHaveCount(rows.length, { timeout: 15_000 });
    // The board orders the rows by entry number, which the run does not
    // set.
    const values = async (row: number) =>
      (await shown.nth(row).getByRole("cell").allInnerTexts()).join(" ");
    const read = await Promise.all(rows.map((_, row) => values(row)));
    expect(read.toSorted()).toEqual(
      rows.map((row) => row.join(" ")).toSorted(),
    );
    await expect(board.getByText("This examination is closed.")).toBeVisible({
      timeout: 15_000,
    });
    for (const { name, reference } of candidates) {
      await expect(board.getByText(name)).toHaveCount(0);
      await expect(board.getByText(reference)).toHaveCount(0);
    }
  });
}

/**
 * The run "rank of entries": the results of the examination `id` give
 * each of its `count` entries its rank, once the assessment platform has
 * followed the last completion and computed the ranks again, within 30
 * seconds of it, which its administrator reloads them for.
 */
export async function rankRun(
  runs: Runs,
  administrator: Page,
  id: string,
  count: number,
): Promise<void> {
  await runs.run("rank of entries", async () => {
    await expect(async () => {
      await administrator.goto(`/examinations/${id}/results`);
      for (let rank = 1; rank <= count; rank += 1) {
        // In the text of its row the rank ends the row, comes before
        // ", within the cut", or runs straight on into the list of the
        // entry's score reports, as in "of 2Score report", where `\b`
        // finds no boundary; the lookahead ends the number in each case
        // and keeps "of 2" from matching "of 20".
        await expect(
          administrator.getByText(
            new RegExp(`\\b${EXAMINATIONS.results.rankOf(rank, count)}(?!\\d)`),
          ),
        ).toBeVisible({ timeout: 2_000 });
      }
    }).toPass({ timeout: 45_000 });
  });
}

/** The name of a run of `reportRuns`. */
export type ReportRun =
  | "report downloaded"
  | "report verified by code"
  | "report looked up by number";

/** The symbols of a report number: those of an access code. */
const REPORT_NUMBER = /^[0-9A-Z]{16}$/;

/** A score report as its candidate downloads it. */
interface DownloadedReport {
  readonly number: string;
  /** What its PDF document says, and its QR code. */
  readonly texts: readonly string[];
  readonly qrCode: string;
}

/**
 * Re-enters `code` on `page` until the released result offers its score
 * report, which the assessment platform issues within 60 seconds of the
 * release, and downloads it: a PDF document of one page, named by its
 * number.
 */
async function downloadReport(
  page: Page,
  code: string,
): Promise<DownloadedReport> {
  const button = page.getByRole("button", {
    name: "Download the score report",
  });
  await expect(async () => {
    await enterCode(page, code);
    await expect(button).toBeVisible({ timeout: 5_000 });
  }).toPass({ timeout: 90_000, intervals: [5_000] });
  const downloading = page.waitForEvent("download");
  await button.click();
  const download = await downloading;
  const [, number = ""] =
    /^Score report (.*)\.pdf$/.exec(download.suggestedFilename()) ?? [];
  expect(number).toMatch(REPORT_NUMBER);
  const pages = readReportDocument(readFileSync(await download.path()));
  expect(pages).toHaveLength(1);
  return {
    number,
    texts: pages[0]?.texts ?? [],
    qrCode: pages[0]?.qrCode ?? "",
  };
}

/** The value that `texts` of a report give under `label`. */
function valueOf(texts: readonly string[], label: string): string | undefined {
  return texts[texts.indexOf(label) + 1];
}

/** The scores that `texts` of a report give, each its label and value. */
function scoresOf(texts: readonly string[]): string[] {
  const scores = texts.slice(
    texts.indexOf("Scores") + 1,
    texts.findIndex((text) => text.startsWith("Issued on: ")),
  );
  return scores.flatMap((label, index) =>
    index % 2 === 0 ? [`${label} ${scores[index + 1] ?? ""}`] : [],
  );
}

/**
 * The run "reports printed by staff": `administrator` downloads the score
 * reports of the examination `id` as one document, which holds a page for each
 * of `candidates`, in the order of their entry numbers.
 */
export async function printedReportsRun(
  runs: Runs,
  administrator: Page,
  id: string,
  candidates: readonly string[],
): Promise<void> {
  const { downloadReports } = EXAMINATIONS.results;
  await runs.run("reports printed by staff", async () => {
    // Until its report is issued, within 60 seconds of the release, a
    // candidate is listed as one who has none.
    await expect(async () => {
      await administrator.goto(`/examinations/${id}/results`);
      await press(administrator, "More");
      const downloading = administrator.waitForEvent("download");
      await press(administrator, downloadReports);
      const file = readFileSync(await (await downloading).path());
      const reports = readReportDocument(file).map(({ texts, qrCode }) => ({
        name: valueOf(texts, "Name"),
        entry: Number(valueOf(texts, "Entry number")),
        isVerifiable: qrCode !== undefined,
      }));
      expect(reports.every(({ isVerifiable }) => isVerifiable)).toBe(true);
      expect(reports.map(({ name }) => name).toSorted()).toEqual(
        [...candidates].sort(),
      );
      const entries = reports.map(({ entry }) => entry);
      expect(entries).toEqual(entries.toSorted((one, other) => one - other));
    }).toPass({ timeout: 90_000, intervals: [5_000] });
  });
}

/** A score as a candidate reads it: its label, and its value. */
export type ShownScore = readonly [label: string, value: string];

/** `texts` as a reader sees them, each run of white space one space. */
function onOneLine(texts: readonly string[]): string[] {
  return texts.map((text) => text.replace(/\s+/g, " ").trim());
}

/** The scores of the result `page` shows, each its label and value. */
export async function shownScores(page: Page): Promise<string[]> {
  return onOneLine([
    ...(await page.locator(".total").allInnerTexts()),
    ...(await page.locator(".values").first().locator("> div").allInnerTexts()),
  ]);
}

/**
 * The run "result comes later": the examination has closed, and until its
 * results are released, the access code `code` shows on `page` that they
 * are not.
 */
export async function resultLaterRun(
  runs: Runs,
  page: Page,
  code: string,
): Promise<void> {
  await runs.run("result comes later", async () => {
    await enterCode(page, code);
    await expect(
      page.getByText("The results are not released yet."),
    ).toBeVisible();
  });
}

/**
 * The run `name`: the released result of the access code `code`, which
 * `page` shows, holds `scores` and no other, in their order, and so does
 * its score report.
 */
export async function scoresReadRun(
  runs: Runs,
  name: string,
  { page, code }: { readonly page: Page; readonly code: string },
  scores: readonly ShownScore[],
): Promise<void> {
  await runs.run(name, async () => {
    const expected = scores.map((score) => score.join(" "));
    // A mark given just before reaches the result within moments.
    await expect(async () => {
      await enterCode(page, code);
      await expect
        .poll(() => shownScores(page), { timeout: 5_000 })
        .toEqual(expected);
    }).toPass({ timeout: 30_000 });
    const { texts } = await downloadReport(page, code);
    expect(scoresOf(texts)).toEqual(expected);
  });
}

/**
 * The runs of `names` on the score report of the released result that
 * `candidate`, of the access code `code`, reads on `page`: the candidate
 * downloads its PDF document, which holds their name; a reader decodes the
 * signed statement of its QR code, verifies it with the organisation's keys,
 * and sees a statement changed fail; and another, who has only its number,
 * looks it up and sees the name and the scores the report shows, and that a
 * number of no report has none.
 */
export async function reportRuns(
  runs: Runs,
  browser: Browser,
  {
    page,
    code,
    candidate,
  }: {
    readonly page: Page;
    readonly code: string;
    readonly candidate: string;
  },
  names: readonly ReportRun[],
): Promise<void> {
  const downloaded = downloadReport(page, code);
  // A report never issued fails each run that asks for it.
  downloaded.catch(() => undefined);
  const checks: Record<ReportRun, () => Promise<void>> = {
    "report downloaded": async () => {
      const { texts } = await downloaded;
      expect(valueOf(texts, "Name")).toBe(candidate);
      expect(scoresOf(texts)).not.toHaveLength(0);
    },
    "report verified by code": async () => {
      const { number, texts, qrCode } = await downloaded;
      const [address, statement = ""] = qrCode.split("#");
      expect(texts).toContain(`Report page: ${address ?? ""}`);
      const [header = "", payload = "", signature = ""] = statement.split(".");
      const { kid } = JSON.parse(
        Buffer.from(header, "base64url").toString(),
      ) as { readonly kid: string };
      const keys =
        texts
          .find((text) => text.startsWith("Keys that verify it: "))
          ?.split(": ")[1] ?? "";
      const answer = await page.request.get(keys);
      expect(answer.ok(), `${keys}: ${await answer.text()}`).toBe(true);
      const read = (await answer.json()) as {
        readonly keys: readonly (JsonWebKey & { readonly kid: string })[];
      };
      const key = read.keys.find((each) => each.kid === kid);
      expect(key, `key ${kid}`).toBeDefined();
      const claims = JSON.parse(
        Buffer.from(payload, "base64url").toString(),
      ) as Record<string, unknown>;
      expect(claims).toMatchObject({ number, name: candidate });
      expect(verifies(statement, key ?? {})).toBe(true);
      const changed = Buffer.from(
        JSON.stringify({ ...claims, name: `${candidate} Putra` }),
      ).toString("base64url");
      expect(verifies(`${header}.${changed}.${signature}`, key ?? {})).toBe(
        false,
      );
    },
    "report looked up by number": async () => {
      const { number, texts } = await downloaded;
      // The reader mistypes the number on the lookup page, and then types
      // it rightly.
      const reader = await newPage(browser);
      await reader.goto("/reports/AAAAAAAAAAAAAAAA");
      await expect(
        reader.getByText(
          "No report has this number. Check it, and type it again.",
        ),
      ).toBeVisible();
      await expect(reader.getByText(candidate)).toHaveCount(0);
      await reader.getByLabel("Report number").fill(number);
      await reader.getByRole("button", { name: "Check" }).click();
      await expect(
        reader.getByRole("status").filter({
          hasText: "This report is issued, and shows the following.",
        }),
      ).toBeVisible();
      await expect(reader.getByText(candidate)).toBeVisible();
      // The scores follow the values of the candidate and the examination.
      const shown = reader.locator(".values").nth(1).locator("> div");
      expect(onOneLine(await shown.allInnerTexts())).toEqual(scoresOf(texts));
    },
  };
  for (const name of names) {
    await runs.run(name, checks[name]);
  }
}

/**
 * The run "no report when terminated", and where its entries are ranked by
 * `rank` the run "no rank when terminated": an examination of the reference
 * simulation `programme`, whose test is `test`, issues score reports; its
 * candidate, who chose the parts titled `parts` where the test has parts to
 * choose, starts, and an invigilator ends their examination for misconduct;
 * once the examination is closed and the result released, the candidate
 * reads that no report is issued for it, and is offered none, and staff read
 * the final result as terminated, without a rank.
 */
export async function terminatedRuns(
  runs: Runs,
  browser: Browser,
  {
    programme,
    test,
    parts,
    rank,
  }: {
    readonly programme: string;
    readonly test: string;
    readonly parts?: readonly string[];
    readonly rank?: readonly string[];
  },
): Promise<void> {
  const mark = crypto.randomUUID().slice(0, 8);
  const dewi = { name: "Dewi Lestari", reference: `${mark}-1` };
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme,
    test,
    candidates: [dewi],
    mark,
    ...(rank === undefined ? {} : { rank: { outcomes: rank, isRead: false } }),
    scoreReports: true,
  });
  if (parts !== undefined) {
    await giveNeeded(administrator, id, dewi, { parts });
  }
  const candidate = await newPage(browser);
  await enterCode(candidate, codeOf(dewi));
  await candidate.getByRole("button", { name: "Start" }).click();
  await expect(candidate.locator("provatia-item").first()).toBeVisible();
  await runs.run("no report when terminated", async () => {
    const [entry] = await entriesOf(administrator, id);
    await administrator.goto(
      `/examinations/${id}/invigilation/${entry?.id ?? ""}`,
    );
    await press(administrator, EXAMINATIONS.invigilation.end);
    await administrator
      .getByRole("alertdialog")
      .getByLabel(EXAMINATIONS.moves.reason)
      .fill("A second telephone on the desk");
    await confirm(administrator, EXAMINATIONS.invigilation.end);
    await expect(
      administrator.getByText(EXAMINATIONS.invigilation.endedOne(dewi.name)),
    ).toBeVisible();
    // The page learns of the end at its next request to the kernel.
    await expect(candidate.getByRole("heading", { level: 1 })).toContainText(
      "Your examination was ended for you.",
      { timeout: 30_000 },
    );
    await closeExamination(administrator, id);
    await releaseOnceScored(administrator, id, 1);
    await enterCode(candidate, codeOf(dewi));
    await expect(
      candidate.getByText(
        "No score report is issued for this result: your examination was ended for you.",
      ),
    ).toBeVisible();
    await expect(
      candidate.getByRole("button", { name: "Download the score report" }),
    ).toHaveCount(0);
  });
  if (rank === undefined) {
    return;
  }
  await runs.run("no rank when terminated", async () => {
    const listed = await administrator.request.get(
      `/v1/examinations/${id}/results`,
    );
    const { data } = (await listed.json()) as {
      readonly data: readonly {
        readonly attempts: readonly unknown[];
        readonly rank?: unknown;
      }[];
    };
    expect(data).toHaveLength(1);
    expect(data[0]?.attempts).toMatchObject([
      { status: "final", terminated: true },
    ]);
    expect(data[0]?.rank).toBeUndefined();
  });
}
