/**
 * What the tests of the candidate pages share: an examination of the
 * examination package, `content/examination`, published through the API
 * with one entry, and its admission.
 */
import { test as base, expect, type Page } from "@playwright/test";
import { packageArchive } from "@provatia/kernel-testing/package-archive";
import { listBrowserExamKeys } from "@provatia/platform-testing/examinations";
import { editedPackage } from "@provatia/platform-testing/packages";
import type {
  AdmittedEvery,
  CandidateRecord,
  CandidatesRead,
  CreateExamination,
  DisclosedAccessCode,
  Entry,
  Examination,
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

import { ENGLISH } from "../../src/locales/english.ts";
import { PAGES } from "../page.ts";

/** The organisation of the suite, as `@provatia/platform-testing` makes it. */
export const ORGANIZATION = "Northfield Examinations Board";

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
 * Has the kernel refuse to open an attempt on `page`, as it does from outside
 * Safe Exam Browser, until the function returned is called.
 */
export async function refuseOpening(page: Page): Promise<() => Promise<void>> {
  const session = "**/v1/candidate-session";
  await page.route(session, (route) =>
    route.fulfill({
      status: 403,
      contentType: "application/problem+json",
      headers: { "Access-Control-Allow-Origin": "*" },
      json: { code: "safe_exam_browser_required", detail: "another browser" },
    }),
  );
  return () => page.unroute(session);
}

/** Presses Start on the start page of `page`, once it has come. */
export async function pressStart(page: Page): Promise<void> {
  await page.getByRole("button", { name: ENGLISH.start.start }).click();
}

/** Answers the first item of the examination package rightly, on `page`. */
export async function answerFirst(page: Page): Promise<void> {
  await page.getByRole("radio", { name: "Two" }).click();
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
}

/** The examination package. */
const EXAMINATION_PACKAGE = new URL(
  "../../../../content/examination/",
  import.meta.url,
);

/** The name of the candidate of every examination of the tests. */
export const CANDIDATE_NAME = "Ani Wulandari";

/** An examination published with one entry. */
export interface PublishedExamination {
  readonly id: string;
  readonly title: string;
  /** The candidate's reference. */
  readonly reference: string;
  /** The entry's access code. */
  readonly accessCode: string;
}

/** How an examination of the tests differs from the others. */
interface Differences extends Partial<CreateExamination> {
  /** The archive of its package; the examination package unless given. */
  readonly archive?: Uint8Array<ArrayBuffer>;
  /** The QTI identifier of its test; the first of its package unless given. */
  readonly qti_identifier?: string;
  /** The PNP document of its candidate record, which has none unless given. */
  readonly pnp_document?: string;
  /** The Browser Exam Keys it lists; none unless given. */
  readonly browser_exam_keys?: readonly string[];
}

/**
 * An examination of the test of the examination package, open for 2 hours
 * from now and from 10 minutes ago, whose candidates read
 * `candidatesRead`, with one entry, published.
 */
export async function publishedExamination(
  candidatesRead: CandidatesRead,
  {
    archive = packageArchive(EXAMINATION_PACKAGE),
    qti_identifier: named,
    pnp_document: pnp,
    browser_exam_keys: keys,
    ...settings
  }: Differences = {},
): Promise<PublishedExamination> {
  const imported = await importPackage(archive);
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
      ...(pnp === undefined ? {} : { pnp_document: pnp }),
    },
  );
  const title = `Mars, ${crypto.randomUUID()}`;
  const now = Date.now();
  const examination = await asStaff<Examination>("POST", "/v1/examinations", {
    title,
    test: test.id,
    test_version: test.version,
    opens_at: new Date(now - 600_000).toISOString(),
    closes_at: new Date(now + 7_200_000).toISOString(),
    attempt_limit: 1,
    candidates_read: candidatesRead,
    ...settings,
  } satisfies CreateExamination);
  await asStaff("POST", `/v1/examinations/${examination.id}/entries`, {
    candidate_records: [record.id],
  });
  if (keys !== undefined) {
    await listBrowserExamKeys(examination.id, keys);
  }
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

/** Admits the entry of `examination`, once its candidate waits. */
export async function admit(examination: PublishedExamination): Promise<void> {
  const admitted = async () =>
    (
      await asStaff<AdmittedEvery>(
        "POST",
        `/v1/examinations/${examination.id}/admission`,
      )
    ).admitted;
  await expect.poll(admitted).toBe(1);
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
  await admit(examination);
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
 * in another browser, so that {@link admit} leaves it out.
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

/** Terminates the attempt of `examination`, as an invigilator does. */
export async function terminate(
  examination: PublishedExamination,
): Promise<void> {
  const { id } = await entryOf(examination);
  await asStaff(
    "POST",
    `/v1/examinations/${examination.id}/entries/${id}/termination`,
    { reason: "A second telephone on the desk" },
  );
}

/** Erases the candidate record of the entry of `examination`. */
export async function erase(examination: PublishedExamination): Promise<void> {
  const { candidate_record: record } = await entryOf(examination);
  await asStaff("DELETE", `/v1/candidate-records/${record}`);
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
    .poll(async () => (await entryOf(examination)).state)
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
