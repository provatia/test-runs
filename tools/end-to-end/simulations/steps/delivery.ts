/**
 * The runs in a browser of the demands of delivering a real examination,
 * which several testing programmes make alike: each does what the demand
 * asks, on an examination of a reference simulation.
 */
import { type Browser, expect, type Page } from "@playwright/test";
import { ENGLISH as WORDS } from "@provatia/staff-interface/strings";
import { ENGLISH as EXAMINATIONS } from "@provatia/staff-interface/strings/examinations";

import { enterCode, expectPage } from "../../steps/candidate.ts";
import {
  ADMINISTRATOR,
  answer,
  newPage,
  option,
  publishExamination,
} from "../../steps/simulation.ts";
import {
  closeExamination,
  createExamination,
  giveNeeded,
  type Needed,
} from "../../steps/staff.ts";
import { rankOutcomes } from "../../steps/written-simulations.ts";
import { keyShown, optionOf } from "./question-screen.ts";
import type { Runs } from "./runs.ts";

/**
 * The run "items shared with another examination": a second examination of
 * the test of `id`, a draft for the same candidates, names `id` as one of the
 * same test, on its page and in the confirmation of its publication.
 */
async function sharedItems(page: Page, id: string): Promise<void> {
  await page.goto(`/examinations/${id}`);
  const title =
    (await page.getByRole("heading", { level: 1 }).textContent()) ?? "";
  // `publishExamination` titles an examination "<test>, <mark>", and its
  // group of candidates "<test> <mark>".
  await createExamination(page, {
    title: `${title}, afternoon`,
    test: title.split(", ")[0] ?? "",
    group: title.replace(", ", " "),
  });
  const words = EXAMINATIONS.examinations;
  const named = words.sameTestAs(title);
  const shared = page.getByRole("list", { name: words.sharedItems });
  await expect(shared).toContainText(named);
  await page.getByRole("button", { name: /^Publish for / }).click();
  const confirmation = page.getByRole("alertdialog");
  await expect(confirmation).toContainText(named);
  await confirmation.getByRole("button", { name: WORDS.cancel }).click();
}

/** The entries of the examination `id`, as its staff session `page` reads them. */
export async function entriesOf(
  page: Page,
  id: string,
): Promise<
  readonly {
    readonly id: string;
    readonly name: string;
    readonly reference: string;
    readonly state: string;
    readonly attempt_count: number;
  }[]
> {
  const listed = await page.request.get(`/v1/examinations/${id}/entries`);
  return ((await listed.json()) as { data: [] }).data;
}

/** The checks of `deliveryRuns`, by the names of their runs. */
const CHECKS = {
  "report of the examination": async (page: Page, id: string) => {
    const entries = await entriesOf(page, id);
    const [entry] = entries;
    const happened = "The power failed in the room for a minute.";
    await page.goto(`/examinations/${id}/invigilation/${entry?.id ?? ""}`);
    await page
      .getByRole("textbox", { name: EXAMINATIONS.incidents.text })
      .fill(happened);
    await page
      .getByRole("button", { name: EXAMINATIONS.incidents.record })
      .click();
    await expect(
      page.getByRole("listitem").filter({ hasText: happened }),
    ).toHaveCount(1);
    await page.goto(`/examinations/${id}`);
    await page
      .getByRole("link", { name: EXAMINATIONS.report.title })
      .first()
      .click();
    const attendance = page
      .getByRole("region", {
        name: EXAMINATIONS.report.attendance(entries.length),
      })
      .getByRole("row");
    // One row heads the columns.
    await expect(attendance).toHaveCount(entries.length + 1);
    for (const { name } of entries) {
      await expect(attendance.filter({ hasText: name })).toHaveCount(1);
    }
    await expect(
      page.getByText(`${entry?.name ?? ""}: ${happened}`),
    ).toBeVisible();
    await expect(page.getByText(EXAMINATIONS.report.unsigned)).toBeVisible();
    await page.getByRole("button", { name: EXAMINATIONS.report.sign }).click();
    const signature = page
      .getByRole("listitem")
      .filter({ hasText: EXAMINATIONS.report.holds });
    await expect(signature).toContainText(ADMINISTRATOR);
    await page.reload();
    await expect(signature).toContainText(ADMINISTRATOR);
  },
  "items shared with another examination": sharedItems,
  "cut of the rank": async (page: Page, id: string) => {
    await page.goto(`/examinations/${id}/results`);
    await expect(
      page
        .getByText(/\brank 1 of \d+, within the cut, which holds \d+ entr/)
        .first(),
    ).toBeVisible();
    await expect(
      page.getByText(/\brank \d+ of \d+, outside the cut, which holds/).first(),
    ).toBeVisible();
  },
};

/** The name of a run of `deliveryRuns`. */
export type DeliveryRun = keyof typeof CHECKS;

/**
 * The runs on the published examination `id`, as its administrator
 * `administrator` sees it, of those named in `names`.
 */
export async function deliveryRuns(
  runs: Runs,
  administrator: Page,
  id: string,
  names: readonly DeliveryRun[],
): Promise<void> {
  for (const name of names) {
    await runs.run(name, () => CHECKS[name](administrator, id));
  }
}

/**
 * A candidate enters with `code`, starts, and answers and ends the test as
 * `take` does.
 */
async function takeTest(
  browser: Browser,
  code: string,
  take: (page: Page) => Promise<void>,
): Promise<void> {
  const page = await newPage(browser);
  await enterCode(page, code);
  await page.getByRole("button", { name: "Start" }).click();
  await take(page);
  await expectPage(page, "Done. All your answers are saved.");
  await page.context().close();
}

/**
 * The run "cut at three times the places": an examination of the reference
 * simulation `programme`, whose test is `test` and begins with TWK of SKD,
 * has one place and the cut `label`, and five candidates, who answer 3, 2,
 * 1, 1, and no question rightly and end with `end`. The third and the
 * fourth share the third rank, at the cut, so four pass and the last does
 * not. The thresholds are left out, which would ask each candidate to
 * answer most of the test.
 */
export async function cutRun(
  runs: Runs,
  browser: Browser,
  {
    programme,
    test,
    label,
    end,
  }: {
    readonly programme: string;
    readonly test: string;
    readonly label: string;
    readonly end: (page: Page) => Promise<void>;
  },
): Promise<void> {
  const mark = crypto.randomUUID().slice(0, 8);
  const candidates = [3, 2, 1, 1, 0].map((count, index) => ({
    name: `Peserta ${"ABCDE"[index] ?? ""}`,
    reference: `${mark}-${String(index + 1)}`,
    count,
  }));
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme,
    test,
    candidates,
    mark,
    rank: {
      outcomes: ["SCORE"],
      isRead: false,
      cut: { places: 1, multiple: 3, label },
    },
  });
  for (const candidate of candidates) {
    await takeTest(browser, codeOf(candidate), async (page) => {
      for (let count = 0; count < candidate.count; count += 1) {
        const best = optionOf(await keyShown(page));
        await answer(page, best);
        await page.locator('[part="next"]').click();
        await expect(option(page, best)).not.toBeChecked();
      }
      await end(page);
    });
  }
  await closeExamination(administrator, id);
  await runs.run("cut at three times the places", async () => {
    await expect(async () => {
      await administrator.goto(`/examinations/${id}/results`);
      const { rankOf, cutOf } = EXAMINATIONS.results;
      for (const [rank, isWithin, count] of [
        [1, true, 1],
        [2, true, 1],
        [3, true, 2],
        [5, false, 1],
      ] as const) {
        await expect(
          administrator.getByText(
            new RegExp(`\\b${rankOf(rank, 5)}, ${cutOf(isWithin, 4)}`),
          ),
        ).toHaveCount(count, { timeout: 2_000 });
      }
    }).toPass({ timeout: 45_000 });
  });
}

/** A candidate of `tieRun`, by how they take the test, and what they need. */
interface Tied {
  readonly take: (page: Page) => Promise<void>;
  readonly needed?: Needed;
}

/**
 * The run "ties broken in order": the reference simulation `programme`,
 * whose test is `test`, ranks as its format sheet says, and the candidates
 * `tied`, who all have the score `score`, stand in the ranks 1, 2, and so on
 * in the order in which they are given, which the test takes from the
 * owner's rule and not from the sheet. The last of them ends first.
 */
export async function tieRun(
  runs: Runs,
  browser: Browser,
  {
    programme,
    test,
    score,
    tied,
    prepare,
  }: {
    readonly programme: string;
    readonly test: string;
    readonly score: string;
    readonly tied: readonly Tied[];
    /** What the examination `id` needs of staff before it is taken. */
    readonly prepare?: (administrator: Page, id: string) => Promise<void>;
  },
): Promise<void> {
  const mark = crypto.randomUUID().slice(0, 8);
  const candidates = tied.map((of, index) => ({
    ...of,
    name: `Peserta ${"ABC"[index] ?? ""}`,
    reference: `${mark}-${String(index + 1)}`,
  }));
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme,
    test,
    candidates,
    mark,
    rank: { outcomes: rankOutcomes(programme), isRead: false },
  });
  for (const candidate of candidates) {
    if (candidate.needed !== undefined) {
      await giveNeeded(administrator, id, candidate, candidate.needed);
    }
  }
  await prepare?.(administrator, id);
  for (const candidate of candidates.toReversed()) {
    await takeTest(browser, codeOf(candidate), candidate.take);
  }
  await closeExamination(administrator, id);
  await runs.run("ties broken in order", async () => {
    await expect(async () => {
      await administrator.goto(`/examinations/${id}/results`);
      for (const [index, { name }] of candidates.entries()) {
        const row = administrator
          .getByRole("listitem")
          .filter({ hasText: name });
        const rank = EXAMINATIONS.results.rankOf(index + 1, candidates.length);
        await expect(row).toContainText(rank, { timeout: 2_000 });
        await expect(row).toContainText(score, { timeout: 2_000 });
      }
    }).toPass({ timeout: 45_000 });
  });
}

/**
 * The run "no question before start": the page of a candidate who is on the
 * start page shows no question.
 */
export async function noQuestionBeforeStart(
  runs: Runs,
  candidate: Page,
): Promise<void> {
  await runs.run("no question before start", async () => {
    await expect(
      candidate.getByRole("button", { name: "Start" }),
    ).toBeVisible();
    await expect(candidate.locator("provatia-item")).toHaveCount(0);
  });
}
