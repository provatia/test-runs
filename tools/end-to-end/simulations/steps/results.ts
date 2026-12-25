/**
 * The runs in a browser of the demands on results that several testing
 * programmes make alike: the public score board of an examination, and the
 * score report of a result, which its candidate downloads and anyone looks
 * up and verifies.
 */
import { type Browser, expect, type Page } from "@playwright/test";
import { ENGLISH as EXAMINATIONS } from "@provatia/staff-interface/strings/examinations";
import { createPublicKey, verify } from "node:crypto";
import { readFileSync } from "node:fs";

import { enterCode, expectPage } from "../../steps/candidate.ts";
import { newPage, publishExamination } from "../../steps/simulation.ts";
import {
  closeExamination,
  giveNeeded,
  releaseOnceScored,
} from "../../steps/staff.ts";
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
  // The title and the rows come in one answer.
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

/** A score report as its candidate's page reads it. */
interface CandidateReport {
  readonly number: string;
  readonly name: string;
  readonly qr_code: string;
  readonly keys: string;
}

/** The symbols of a report number: those of an access code. */
const REPORT_NUMBER = /^[0-9A-Z]{16}$/;

/**
 * Re-enters `code` on `page` until the released result offers its score
 * report, which the assessment platform issues within 60 seconds of the
 * release, and opens it; answers the report as the page read it.
 */
async function openReport(page: Page, code: string): Promise<CandidateReport> {
  const open = page.getByRole("button", { name: "Open the score report" });
  await expect(async () => {
    await enterCode(page, code);
    await expect(open).toBeVisible({ timeout: 5_000 });
  }).toPass({ timeout: 90_000, intervals: [5_000] });
  const answer = page.waitForResponse(/\/v1\/entry\/reports\//);
  await open.click();
  const report = (await (await answer).json()) as CandidateReport;
  await expectPage(page, "Score report");
  return report;
}

/**
 * The outcomes of the report shown on `page`, each its label and value,
 * which follow the values of the candidate and the examination.
 */
function shownOutcomes(page: Page): Promise<string[]> {
  return page.locator(".values").nth(1).locator("> div").allInnerTexts();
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
 * The run "result comes later": the end page `page` shows says that the
 * candidate reads their result once it is released, as it does only where
 * it gives none.
 */
export async function resultLaterRun(runs: Runs, page: Page): Promise<void> {
  await runs.run("result comes later", () =>
    expect(page.getByText("here once released")).toBeVisible(),
  );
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
    await openReport(page, code);
    expect(onOneLine(await shownOutcomes(page))).toEqual(expected);
  });
}

/** Whether `statement`, a JWS in compact form, verifies with `key`. */
function verifies(statement: string, key: JsonWebKey): boolean {
  const [header = "", payload = "", signature = ""] = statement.split(".");
  return verify(
    null,
    Buffer.from(`${header}.${payload}`),
    createPublicKey({ key, format: "jwk" }),
    Buffer.from(signature, "base64url"),
  );
}

/**
 * The runs of `names` on the score report of the released result that
 * `candidate`, of the access code `code`, reads on `page`: the candidate
 * opens it and downloads its PDF document; a reader verifies the signed
 * statement of its QR code with the organisation's keys, and sees a
 * statement changed fail; and another, who has only its number, looks it up
 * and sees the name and the scores the report shows, and that a number of
 * no report has none.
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
  const opened = openReport(page, code);
  // A report never issued fails each run that asks for it.
  opened.catch(() => undefined);
  const checks: Record<ReportRun, () => Promise<void>> = {
    "report downloaded": async () => {
      const { number } = await opened;
      await expect(page.getByText(candidate).first()).toBeVisible();
      const downloading = page.waitForEvent("download");
      await page.getByRole("button", { name: "Download the PDF" }).click();
      const download = await downloading;
      expect(download.suggestedFilename()).toBe(`Score report ${number}.pdf`);
      const document = readFileSync(await download.path());
      expect(document.subarray(0, 5).toString("latin1")).toBe("%PDF-");
    },
    "report verified by code": async () => {
      const { number, qr_code: qrCode, keys } = await opened;
      expect(number).toMatch(REPORT_NUMBER);
      await expect(
        page.getByRole("img", { name: "QR code of this report" }),
      ).toBeVisible();
      const [, statement = ""] = qrCode.split("#");
      const [header = "", payload = "", signature = ""] = statement.split(".");
      const { kid } = JSON.parse(
        Buffer.from(header, "base64url").toString(),
      ) as { readonly kid: string };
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
      const { number } = await opened;
      const shown = await shownOutcomes(page);
      expect(shown).not.toHaveLength(0);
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
      expect(await shownOutcomes(reader)).toEqual(shown);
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
    const listed = await administrator.request.get(
      `/v1/examinations/${id}/entries`,
    );
    const { data } = (await listed.json()) as {
      readonly data: readonly { readonly id: string }[];
    };
    await administrator.goto(
      `/examinations/${id}/invigilation/${data[0]?.id ?? ""}`,
    );
    // Pressed with Enter, as `steps/staff.ts` presses buttons: a
    // click on the dialog's button as it opened ended nothing.
    const end = EXAMINATIONS.invigilation.end;
    await administrator
      .getByRole("button", { name: end, exact: true })
      .press("Enter");
    await administrator
      .getByRole("alertdialog")
      .getByRole("button", { name: end, exact: true })
      .press("Enter");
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
      candidate.getByRole("button", { name: "Open the score report" }),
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
