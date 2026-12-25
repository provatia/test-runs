/**
 * What the checks prepare in the assessment platform: an organisation, an
 * administrator signed in, whose session `asStaff` sends, and a published
 * examination.
 */
import { packageArchive } from "@provatia/kernel-testing/package-archive";
import type {
  CandidateRecord,
  DisclosedAccessCode,
  Examination,
} from "@provatia/platform-client";
import { enter, start } from "@provatia/platform-testing/candidates";
import { enrollWithLink } from "@provatia/platform-testing/staff-members";
import {
  asStaff,
  importPackage,
  signInForTests,
} from "@provatia/platform-testing/staff-session";

import { ADDRESSES, compose } from "./environment.ts";
import { forEachOf, prepareTenant, send } from "./kernel.ts";

/** The examination package. */
const PACKAGE = new URL("../../content/examination/", import.meta.url);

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

/** What the platform's command `args` prints, given `input`. */
function command(args: readonly string[], input = ""): Promise<string> {
  return compose(["exec", "-T", "platform", "provatia-platform", ...args], {
    input,
  });
}

/**
 * Creates an organisation, and signs an administrator of it in, whose email
 * address, unique on the instance, names the organisation.
 */
async function signIn(): Promise<void> {
  const { credential } = await prepareTenant();
  const organization = await command(
    ["organization", "create", "--name", "Performance"],
    credential,
  );
  const emailAddress = `administrator.${organization}@example.org`;
  const link = await command([
    ...["staff", "create-administrator", "--organization", organization],
    ...["--email-address", emailAddress, "--display-name", "Rina Halim"],
  ]);
  process.env["PROVATIA_PLATFORM_PUBLIC_URL"] = `${ADDRESSES.platform}/`;
  await signInForTests(await enrollWithLink(new URL(link), emailAddress));
}

/**
 * Signs in, and publishes an open examination of the test in `archive`, the
 * examination package unless given, with `count` entries, created with the
 * members of `settings` besides.
 */
export async function publishExamination(
  count: number,
  settings: Readonly<Record<string, unknown>> = {},
  archive = packageArchive(PACKAGE),
): Promise<Published> {
  await signIn();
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

/** The entry tokens of the candidates who enter the codes of `entries`. */
export function entryTokens(entries: readonly Entry[]): Promise<string[]> {
  return forEachOf(entries, ({ accessCode }) =>
    enter(ADDRESSES.platform, accessCode),
  );
}

/**
 * Has the candidate of each of `entries`, admitted on entry, start the
 * attempt, give `response` to the item shown first, if they have one, and
 * end it.
 */
export async function completeAttempts(
  entries: readonly (Entry & { readonly response?: object })[],
): Promise<void> {
  await forEachOf(entries, async ({ accessCode, response }) => {
    const access = await start(
      ADDRESSES.platform,
      await enter(ADDRESSES.platform, accessCode),
    );
    const token = String(access["candidate_session_token"]);
    const attempt = `/v1/attempts/${String(access["attempt"])}`;
    if (response !== undefined) {
      const { item, revision } = await send(token, "GET", `${attempt}/item`);
      await send(token, "POST", `${attempt}/items/${String(item)}/responses`, {
        save: "1",
        revision,
        responses: { RESPONSE: response },
      });
    }
    await send(token, "POST", `${attempt}/end`);
  });
}
