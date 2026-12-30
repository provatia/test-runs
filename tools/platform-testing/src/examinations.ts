/**
 * An examination published through the platform's API by the staff session
 * the tests signed in, for what needs candidates who enter one.
 */
import { packageArchive } from "@provatia/kernel-testing/package-archive";
import type {
  CandidateRecord,
  DisclosedAccessCode,
  Examination,
} from "@provatia/platform-client";

import { asStaff, importPackage } from "./staff-session.ts";

/** The examination package. */
const PACKAGE = new URL("../../../content/examination/", import.meta.url);

/** The candidate records that one request enters, at most. */
const MAX_RECORDS = 1000;

/** An entry of an examination. */
export interface Entry {
  readonly entry: string;
  readonly accessCode: string;
}

/** A published examination, with its entries. */
export interface Published {
  readonly id: string;
  readonly entries: readonly Entry[];
}

/**
 * Lists `keys` as the Browser Exam Keys of the draft `examination`, as staff do
 * once the browser has computed them from the configuration they download.
 */
export async function listBrowserExamKeys(
  examination: string,
  keys: readonly string[],
): Promise<void> {
  const path = `/v1/examinations/${examination}`;
  await asStaff("GET", `${path}/safe-exam-browser-configuration`);
  await asStaff("PATCH", path, { browser_exam_keys: keys });
}

/**
 * The result of `task` for each of `items`, in order, 100 at a time: more
 * than an instance's pool has connections, so that it holds them all after.
 */
export async function forEachOf<T, R>(
  items: readonly T[],
  task: (item: T) => Promise<R>,
): Promise<R[]> {
  const results: R[] = [];
  for (let first = 0; first < items.length; first += 100) {
    results.push(
      ...(await Promise.all(items.slice(first, first + 100).map(task))),
    );
  }
  return results;
}

/**
 * Publishes an open examination of the test in `archive`, the examination
 * package unless given, with `count` entries, created with the members of
 * `settings` besides.
 */
export async function publishExamination(
  count: number,
  settings: Readonly<Record<string, unknown>> = {},
  archive = packageArchive(PACKAGE),
): Promise<Published> {
  const { content } = await importPackage(archive);
  const test = content.find(({ kind }) => kind === "test");
  if (test === undefined) {
    throw new Error("the package holds no test");
  }
  const { id } = await asStaff<Examination>("POST", "/v1/examinations", {
    title: "Mars",
    test: test.id,
    test_version: test.version,
    opens_at: new Date(Date.now() - 60_000).toISOString(),
    closes_at: new Date(Date.now() + 7_200_000).toISOString(),
    attempt_limit: 1,
    ...settings,
  });
  const records = await forEachOf(
    Array.from({ length: count }, (_, index) => String(index + 1)),
    (number) =>
      asStaff<CandidateRecord>("POST", "/v1/candidate-records", {
        name: `Candidate ${number}`,
        reference: number,
      }),
  );
  for (let first = 0; first < count; first += MAX_RECORDS) {
    await asStaff("POST", `/v1/examinations/${id}/entries`, {
      candidate_records: records
        .slice(first, first + MAX_RECORDS)
        .map((record) => record.id),
    });
  }
  await asStaff("POST", `/v1/examinations/${id}/publication`);
  const codes: DisclosedAccessCode[] = [];
  let path = `/v1/examinations/${id}/access-codes`;
  for (;;) {
    const { data, next_cursor: next } = await asStaff<{
      readonly data: readonly DisclosedAccessCode[];
      readonly next_cursor?: string;
    }>("GET", path);
    codes.push(...data);
    if (next === undefined) {
      break;
    }
    path = `/v1/examinations/${id}/access-codes?${new URLSearchParams({ cursor: next }).toString()}`;
  }
  return {
    id,
    entries: codes.map(({ entry, access_code }) => ({
      entry,
      accessCode: access_code,
    })),
  };
}
