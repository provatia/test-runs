/**
 * What the tests of the candidate pages share: an examination of the
 * examination package, `content/examination`, published through the API
 * with one entry, and its admission.
 */
import { test as base, expect, type Page } from "@playwright/test";
import { packageArchive } from "@provatia/kernel-testing/package-archive";
import { editedPackage } from "@provatia/platform-testing/packages";
import type {
  Admission,
  CandidateRecord,
  CandidatesRead,
  DeviceCheck,
  DisclosedAccessCode,
  Entry,
  Examination,
  Rank,
  ResultsReleased,
  SolutionsShown,
} from "@provatia/platform-client";
import {
  type ApiRequest,
  recordApiRequests,
  requestsOutsideCandidateEndpoints,
} from "@provatia/platform-testing/screen-check";
import {
  asStaff,
  importPackage,
} from "@provatia/platform-testing/staff-session";
import {
  recordWaysOut,
  type WayOut,
  waysOutOf,
} from "@provatia/player-testing/ways-out";

import { ATTEMPT_STRINGS } from "../../src/locales/attempt.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { INDONESIAN } from "../../src/locales/indonesian.ts";
import { CHOICE_LABELS, LANGUAGE_NAMES } from "../../src/locales/languages.ts";
import type { Language, Strings } from "../../src/locales/locale.ts";
import { PRODUCT } from "../../src/page/title.ts";

/** The organisation of the suite, as `@provatia/platform-testing` makes it. */
export const ORGANIZATION = "Northfield Examinations Board";

/** The path the assessment platform serves the candidate pages under. */
export const PAGES = "/candidate/";

/**
 * The addresses within the candidate pages served at `baseURL`: theirs, the
 * files a page saves, and Safe Exam Browser opened with a configuration,
 * under `seb` or `sebs`.
 */
export function withinPages(baseURL: string | undefined): string[] {
  const pages = new URL(PAGES, baseURL);
  return [pages.href, `blob:${pages.origin}/`, "seb://", "sebs://"];
}

/**
 * A test whose page makes every request to a candidate endpoint of the
 * assessment platform or of the kernel, and offers no way out of the
 * candidate pages but the link that opens Safe Exam Browser, in any state
 * it shows (`specs/platform/safe-exam-browser` "No link out of the
 * attempt"). The pages offer the same ways whatever the examination, so
 * every test of them checks it.
 */
export const test = base.extend<{
  apiRequests: ApiRequest[];
  waysOut: WayOut[];
}>({
  apiRequests: [
    async ({ page }, use) => {
      const recorded = recordApiRequests(page);
      await use(recorded);
      expect(requestsOutsideCandidateEndpoints(recorded)).toEqual([]);
    },
    { auto: true },
  ],
  waysOut: [
    async ({ page, baseURL }, use) => {
      const recorded: WayOut[] = [];
      await page.exposeFunction("provatiaWayOut", (way: WayOut) => {
        recorded.push(way);
      });
      await page.addInitScript(recordWaysOut);
      page.on("popup", (popup) => {
        recorded.push({ by: "window", address: popup.url() });
      });
      await use(recorded);
      expect(waysOutOf(recorded, withinPages(baseURL))).toEqual([]);
    },
    { auto: true },
  ],
});

/** Enters `accessCode` on the entry page, in English, as a paste does. */
export async function enterCode(page: Page, accessCode: string): Promise<void> {
  await page.goto(PAGES);
  await page.getByLabel(ENGLISH.entry.accessCode).fill(accessCode);
}

/**
 * Presses Start on the start page `page` shows in the language of `strings`,
 * once the page has come.
 */
export async function pressStart(
  page: Page,
  strings: Strings = ENGLISH,
): Promise<void> {
  await page.getByRole("button", { name: strings.start.start }).click();
}

/** Expects `page` to show the page titled `title`. */
export async function expectPage(page: Page, title: string): Promise<void> {
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(title);
}

/** `symbols` in the groups of four a code or a number is printed in. */
export function grouped(symbols: string): string {
  return symbols.replace(/.{4}(?=.)/g, "$& ");
}

/** The examination package. */
const EXAMINATION_PACKAGE = new URL(
  "../../../../content/examination/",
  import.meta.url,
);

/** The name of the candidate of every examination of the tests. */
export const CANDIDATE_NAME = "Ani Wulandari";

/** The strings of a candidate's pages that stand apart, in `language`. */
const ofLanguage = (language: Language) => ({
  attempt: ATTEMPT_STRINGS[language],
  choice: CHOICE_LABELS[language],
  languages: LANGUAGE_NAMES,
  product: PRODUCT,
});

/** The strings of a candidate's pages, by language. */
export const PAGE_STRINGS = {
  en: { ...ofLanguage("en"), pages: ENGLISH },
  id: { ...ofLanguage("id"), pages: INDONESIAN },
};

/** An examination published with one entry. */
export interface PublishedExamination {
  readonly id: string;
  readonly title: string;
  /** The candidate's reference. */
  readonly reference: string;
  /** The entry's access code. */
  readonly accessCode: string;
}

/**
 * What the pages show of `examination` and of its candidate besides their
 * strings, in either language: names, how long an attempt is, numbers, such
 * as that of its questions or a score, and times.
 */
export function dataOf({
  reference,
  title,
}: PublishedExamination): (string | RegExp)[] {
  return [
    CANDIDATE_NAME,
    reference,
    title,
    ORGANIZATION,
    /^\d+( minutes| menit)?$/,
    /^(\w+ \d{1,2}, 2\d{3}, )?\d{2}:\d{2}$/,
    /^(\d{1,2} \w+ 2\d{3}, )?\d{2}\.\d{2}$/,
  ];
}

/** How an examination of the tests differs from the others. */
interface Differences {
  /** When it opens; 10 minutes ago unless given. */
  readonly opensAt?: Date;
  /** When it ends and admits no one; without an end unless given. */
  readonly endsAt?: Date;
  /** The archive of its package; the examination package unless given. */
  readonly archive?: Uint8Array<ArrayBuffer>;
  /** The QTI identifier of its test; the first of its package unless given. */
  readonly test?: string;
  /** The PNP document of its candidate record, which has none unless given. */
  readonly pnpDocument?: string;
  /** Who admits its entries; an invigilator unless given. */
  readonly admittedBy?: Admission;
  /** The attempts an entry may make; one unless given. */
  readonly attemptLimit?: number;
  /** What its candidates check before Start; nothing unless given. */
  readonly deviceCheck?: DeviceCheck;
  /** When its results are released; by staff unless given. */
  readonly resultsReleased?: ResultsReleased;
  /** When its candidates see the solutions; from the close unless given. */
  readonly solutionsShown?: SolutionsShown;
  /** How it ranks its entries; it ranks none unless given. */
  readonly rank?: Rank;
  /** Whether its score board is on; off unless given. */
  readonly scoreBoard?: boolean;
  /** Whether its candidates may cancel a result; they may not unless given. */
  readonly candidatesMayCancel?: boolean;
  /** The minutes its start code changes after; it has none unless given. */
  readonly startCodeMinutes?: number;
  /**
   * The Browser Exam Keys of the versions of Safe Exam Browser in which it
   * is taken; taken in any browser unless given.
   */
  readonly browserExamKeys?: readonly string[];
  /** Whether its results are issued as score reports; not unless given. */
  readonly scoreReports?: boolean;
}

/**
 * An examination of the test of the examination package, open for 2 hours
 * from now and from 10 minutes ago, whose candidates read
 * `candidatesRead`, with one entry, published.
 */
export async function publishedExamination(
  candidatesRead: CandidatesRead,
  {
    opensAt,
    endsAt,
    archive,
    test: named,
    pnpDocument,
    admittedBy,
    attemptLimit = 1,
    deviceCheck,
    resultsReleased,
    solutionsShown,
    rank,
    scoreBoard,
    candidatesMayCancel,
    startCodeMinutes,
    browserExamKeys,
    scoreReports,
  }: Differences = {},
): Promise<PublishedExamination> {
  const imported = await importPackage(
    archive ?? packageArchive(EXAMINATION_PACKAGE),
  );
  const test = imported.content.find(
    (content) =>
      content.kind === "test" &&
      (named === undefined || content.qti_identifier === named),
  );
  if (test === undefined) {
    throw new Error("the examination package holds no test");
  }
  const reference = `2027-${crypto.randomUUID().slice(0, 8)}`;
  const record = await asStaff<CandidateRecord>(
    "POST",
    "/v1/candidate-records",
    {
      name: CANDIDATE_NAME,
      reference,
      ...(pnpDocument === undefined ? {} : { pnp_document: pnpDocument }),
    },
  );
  const title = `Mars, ${crypto.randomUUID()}`;
  const now = Date.now();
  const examination = await asStaff<Examination>("POST", "/v1/examinations", {
    title,
    test: test.id,
    test_version: test.version,
    opens_at: (opensAt ?? new Date(now - 600_000)).toISOString(),
    closes_at: (endsAt ?? new Date(now + 7_200_000)).toISOString(),
    ...(endsAt === undefined ? {} : { ends_at: endsAt.toISOString() }),
    attempt_limit: attemptLimit,
    candidates_read: candidatesRead,
    ...(admittedBy === undefined ? {} : { admitted_by: admittedBy }),
    ...(deviceCheck === undefined ? {} : { device_check: deviceCheck }),
    ...(resultsReleased === undefined
      ? {}
      : { results_released: resultsReleased }),
    ...(solutionsShown === undefined
      ? {}
      : { solutions_shown: solutionsShown }),
    ...(rank === undefined ? {} : { rank }),
    ...(scoreBoard === undefined ? {} : { score_board: scoreBoard }),
    ...(candidatesMayCancel === undefined
      ? {}
      : { candidates_may_cancel: candidatesMayCancel }),
    ...(startCodeMinutes === undefined
      ? {}
      : { start_code_minutes: startCodeMinutes }),
    ...(browserExamKeys === undefined
      ? {}
      : { safe_exam_browser: true, browser_exam_keys: browserExamKeys }),
    ...(scoreReports === undefined ? {} : { score_reports: scoreReports }),
  });
  await asStaff("POST", `/v1/examinations/${examination.id}/entries`, {
    candidate_records: [record.id],
  });
  await asStaff("POST", `/v1/examinations/${examination.id}/publication`);
  const disclosed = await asStaff<{
    readonly data: readonly DisclosedAccessCode[];
  }>("GET", `/v1/examinations/${examination.id}/access-codes`);
  const code = disclosed.data[0];
  if (code === undefined) {
    throw new Error("the examination's entry has no access code");
  }
  return { id: examination.id, title, reference, accessCode: code.access_code };
}

/** Admits every waiting entry of `examination`. */
export async function admitEvery(
  examination: PublishedExamination,
): Promise<void> {
  await asStaff("POST", `/v1/examinations/${examination.id}/admission`);
}

/**
 * Takes `examination` on `page` up to its first item: enters its code,
 * waits, is admitted, and presses Start.
 */
export async function startAttempt(
  page: Page,
  examination: PublishedExamination,
): Promise<void> {
  await enterCode(page, examination.accessCode);
  await expectPage(page, ENGLISH.waiting.heading(CANDIDATE_NAME));
  await admitEvery(examination);
  await pressStart(page);
  await expect(page.locator("provatia-item [part=body]")).toBeVisible();
}

/** The entry of `examination`, as the staff read it. */
export async function entryOf(
  examination: PublishedExamination,
): Promise<Entry> {
  const { data } = await asStaff<{ readonly data: readonly Entry[] }>(
    "GET",
    `/v1/examinations/${examination.id}/entries`,
  );
  const [entry] = data;
  if (entry === undefined) {
    throw new Error("the examination has no entry");
  }
  return entry;
}

/**
 * Admits the entry of `examination`, which waits while its attempt is open
 * in another browser, so that an admission of every entry leaves it out.
 */
export async function readmit(
  examination: PublishedExamination,
): Promise<void> {
  const { id } = await entryOf(examination);
  await asStaff(
    "POST",
    `/v1/examinations/${examination.id}/entries/${id}/admission`,
  );
}

/** Refuses the waiting entry of `examination`. */
export async function refuse(examination: PublishedExamination): Promise<void> {
  const { id } = await entryOf(examination);
  await asStaff(
    "POST",
    `/v1/examinations/${examination.id}/entries/${id}/refusal`,
  );
}

/** Withdraws the entry of `examination`. */
export async function withdraw(
  examination: PublishedExamination,
): Promise<void> {
  const { id } = await entryOf(examination);
  await asStaff(
    "POST",
    `/v1/examinations/${examination.id}/entries/${id}/withdrawal`,
  );
}

/** Moves the entry of `examination` to `makeUp`, for an illness. */
export async function move(
  examination: PublishedExamination,
  makeUp: PublishedExamination,
): Promise<void> {
  const { id } = await entryOf(examination);
  await asStaff(
    "POST",
    `/v1/examinations/${examination.id}/entries/${id}/move`,
    { examination: makeUp.id, reason: "Taken ill, 09:20" },
  );
}

/** Ends the admission to `examination`, whose `closes_at` is then past. */
export async function endAdmission(
  examination: PublishedExamination,
): Promise<void> {
  await asStaff("PATCH", `/v1/examinations/${examination.id}`, {
    closes_at: new Date(Date.now() - 60_000).toISOString(),
  });
}

/** Sets the end of `examination`, and of its admission, `seconds` from now. */
export async function endIn(
  examination: PublishedExamination,
  seconds: number,
): Promise<void> {
  const end = new Date(Date.now() + seconds * 1_000).toISOString();
  await asStaff("PATCH", `/v1/examinations/${examination.id}`, {
    closes_at: end,
    ends_at: end,
  });
}

/** Terminates the attempt of `examination`, as an invigilator does. */
export async function terminate(
  examination: PublishedExamination,
): Promise<void> {
  const { id } = await entryOf(examination);
  await asStaff(
    "POST",
    `/v1/examinations/${examination.id}/entries/${id}/termination`,
  );
}

/** Closes `examination`, which terminates an attempt in progress. */
export async function close(examination: PublishedExamination): Promise<void> {
  await asStaff("POST", `/v1/examinations/${examination.id}/close`);
}

/**
 * Waits until the assessment platform has learnt from the kernel that the
 * attempt of the entry of `examination` is completed.
 */
export async function completion(
  examination: PublishedExamination,
): Promise<void> {
  await expect
    .poll(async () => (await entryOf(examination)).state, { timeout: 30_000 })
    .toBe("completed");
}

/** Closes `examination`, its attempt completed, and releases its results. */
export async function closeAndRelease(
  examination: PublishedExamination,
): Promise<void> {
  await completion(examination);
  await close(examination);
  await asStaff("POST", `/v1/examinations/${examination.id}/release`);
}

/**
 * The start page of `examination`, whose code the candidate entered in the
 * language of `strings` and an invigilator admitted, unless it admits by
 * code.
 */
export async function startPage(
  page: Page,
  examination: PublishedExamination,
  strings: Strings = ENGLISH,
): Promise<void> {
  await page.goto(PAGES);
  await page.getByLabel(strings.entry.accessCode).fill(examination.accessCode);
  await expectPage(page, strings.waiting.heading(CANDIDATE_NAME));
  await admitEvery(examination);
  await expectPage(page, strings.start.heading(CANDIDATE_NAME));
}

/** The device check on `page`, and Start. */
export function deviceCheckOf(page: Page) {
  const check = page.locator("provatia-device-check");
  return {
    step: check.locator("#step"),
    status: check.getByRole("status"),
    timer: check.getByRole("timer"),
    button: (name: string) => check.getByRole("button", { name, exact: true }),
    start: page.getByRole("button", { name: ENGLISH.start.start }),
  };
}

/** The outcomes candidates read of {@link sectionScores}, by their labels. */
export const LABELS = [
  ["SCORE", "Total"],
  ["TWK", "Tes Wawasan Kebangsaan (TWK)"],
  ["TIU", "Tes Intelegensia Umum (TIU)"],
  ["TKP", "Tes Karakteristik Pribadi TKP"],
] as const;

/**
 * An outcome for candidates of {@link sectionScores} that holds no value,
 * as the score of a part not presented, which no result shows.
 */
const NOT_PRESENTED = ["WAWANCARA", "Wawancara"] as const;

/**
 * The examination package whose test declares the section scores of SKD
 * CPNS, which it sets, each for candidates under its label of
 * {@link LABELS}, {@link NOT_PRESENTED}, which it leaves NULL, and an
 * outcome declared for no view.
 */
export function sectionScores(): Uint8Array<ArrayBuffer> {
  const sections = [
    ["TWK", 150, 95],
    ["TIU", 175, 115],
    ["TKP", 225, 202],
    [NOT_PRESENTED[0], 100, undefined],
    ["RAW", 110, 1],
  ] as const;
  const read = (identifier: string) => {
    const label = [...LABELS, NOT_PRESENTED].find(
      ([outcome]) => outcome === identifier,
    )?.[1];
    return label === undefined
      ? ""
      : ` view="candidate" interpretation="${label}"`;
  };
  const declared = sections
    .map(
      ([identifier, maximum]) =>
        `<qti-outcome-declaration identifier="${identifier}" cardinality="single" base-type="float" normal-maximum="${String(maximum)}"${read(identifier)}/>`,
    )
    .join("");
  const set = sections
    .map(
      ([identifier, , value]) =>
        `<qti-set-outcome-value identifier="${identifier}">${value === undefined ? "<qti-null/>" : `<qti-base-value base-type="float">${String(value)}</qti-base-value>`}</qti-set-outcome-value>`,
    )
    .join("");
  return editedPackage("examination", [
    {
      path: "test.xml",
      from: "examination-mars",
      to: `mars-${crypto.randomUUID()}`,
    },
    {
      path: "test.xml",
      from: 'normal-maximum="12"/>',
      to: `normal-maximum="12"${read("SCORE")}/>${declared}`,
    },
    {
      path: "test.xml",
      from: "<qti-outcome-processing>",
      to: `<qti-outcome-processing>${set}`,
    },
  ]);
}
