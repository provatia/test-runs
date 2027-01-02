/**
 * Management requests that prepare what the npm packages' tests against a
 * kernel need, made with the API credential `PROVATIA_CREDENTIAL` names to
 * the kernel `PROVATIA_URL` names, as `docs/testing.md` describes.
 */
import { testCatEngineCredentials } from "./cat-engine.ts";
import { apiCredential, kernelUrl } from "./environment.ts";
import { packageArchive } from "./package-archive.ts";
import { type RequestBody, sendToKernel } from "./requests.ts";
import { CONTENT, type TestPackage } from "./test-packages.ts";

/** The settings a delivery has beside its test, as the API names them. */
interface DeliverySettings {
  /** What a candidate may see of a completed attempt. */
  readonly review_policy?: "none" | "responses" | "responses_and_solutions";
  /** When its attempts end at the latest, an RFC 3339 time. */
  readonly ends_at?: string;
  /** How long the breaks of an attempt last together at most. */
  readonly break_seconds?: number | undefined;
  /** Whether the end of its attempts waits for every answer. */
  readonly end_waits_for_answers?: boolean;
  readonly part_schedule?: readonly {
    readonly test_part: string;
    readonly opens_at: string;
    readonly closes_at: string;
  }[];
}

/** What sets an attempt apart from one without any of it. */
export interface Opening extends Omit<DeliverySettings, "ends_at"> {
  /** The PNP document of the candidate, who has none otherwise. */
  readonly pnpDocument?: string | undefined;
  /** How many seconds after it is made the delivery ends. */
  readonly endsInSeconds?: number;
}

/** An attempt, and what a candidate connects to it with. */
export interface StartedAttempt {
  readonly attempt: string;
  readonly candidateSessionToken: string;
}

/** Sends a management request and returns the kernel's JSON answer. */
export function manage(
  method: "GET" | "POST",
  path: string,
  body?: RequestBody,
): Promise<Record<string, unknown>> {
  return sendToKernel(kernelUrl(), apiCredential(), method, path, body);
}

/**
 * The entries of each page of the list at `path`, such as `/v1/content`, read a
 * page of 100 at a time by its cursor, as `docs/kernel-api/conventions.md`
 * describes; `T` is the form of an entry.
 */
export async function* pages<T>(path: string): AsyncGenerator<readonly T[]> {
  let cursor: string | undefined;
  do {
    const query = new URLSearchParams({ limit: "100" });
    if (cursor !== undefined) {
      query.set("cursor", cursor);
    }
    const page = await manage("GET", `${path}?${query.toString()}`);
    yield page["data"] as T[];
    cursor = page["next_cursor"] as string | undefined;
  } while (cursor !== undefined);
}

/**
 * The test `qtiIdentifier` names that the tenant holds, if it does. An
 * import adds a version to each document that differs from the one of its QTI
 * identifier here, so a package is imported only when the tenant holds no
 * test of that identifier.
 */
async function heldTest(qtiIdentifier: string): Promise<string | undefined> {
  const query = new URLSearchParams({
    kind: "test",
    qti_identifier: qtiIdentifier,
  });
  const held = await manage("GET", `/v1/content?${query.toString()}`);
  return (held["data"] as { id: string }[])[0]?.id;
}

/**
 * The test of `testPackage` that the tenant holds, importing the package
 * when the tenant does not hold its test. Packages of other tests may hold
 * the same question with other files beside it, which then has two versions.
 */
export async function importedTest(testPackage: TestPackage): Promise<string> {
  const held = await heldTest(testPackage.test);
  if (held !== undefined) {
    return held;
  }
  const directory = new URL(testPackage.directory, CONTENT);
  const imported = await manage(
    "POST",
    "/v1/packages?new_versions=true",
    packageArchive(directory),
  );
  const test = (
    imported["tests"] as { id: string; qti_identifier: string }[]
  ).find(({ qti_identifier }) => qti_identifier === testPackage.test);
  if (test === undefined) {
    throw new Error(`${directory.pathname} holds no test ${testPackage.test}`);
  }
  return test.id;
}

/**
 * Delivers the latest version of the test of `testPackage` with `settings`,
 * importing the package when the tenant does not hold its test.
 */
export async function deliverPackage(
  testPackage: TestPackage,
  settings: DeliverySettings = {},
): Promise<string> {
  const test = await importedTest(testPackage);
  const { version } = (await manage("GET", `/v1/content/${test}`)) as {
    version: number;
  };
  const delivery = await manage("POST", "/v1/deliveries", {
    test,
    test_version: version,
    ...settings,
    ...(testPackage.catEngine === true
      ? { cat_engine_credentials: [testCatEngineCredentials()] }
      : {}),
  });
  return delivery["id"] as string;
}

/**
 * Starts an attempt of `delivery` for `candidate`, with the candidate's PNP
 * document `pnpDocument` where one is given.
 */
export async function startAttempt(
  delivery: string,
  candidate: string,
  pnpDocument?: string,
): Promise<StartedAttempt> {
  const started = await manage("POST", `/v1/deliveries/${delivery}/attempts`, {
    candidate,
    ...(pnpDocument === undefined ? {} : { pnp_document: pnpDocument }),
  });
  return {
    attempt: (started["attempt"] as { id: string }).id,
    candidateSessionToken: (
      started["candidate_session_token"] as { token: string }
    ).token,
  };
}

/** The deliveries that attempts share, by their test and settings. */
const deliveries = new Map<string, Promise<string>>();

/**
 * Starts an attempt of the test of `testPackage` for a candidate of its
 * own. The attempts of one test with the same settings share a delivery,
 * which the first of them makes; one that ends some seconds from now is
 * shared by none.
 */
export async function startAttemptOf(
  testPackage: TestPackage,
  { pnpDocument, endsInSeconds, ...settings }: Opening = {},
): Promise<StartedAttempt> {
  let delivery: Promise<string>;
  if (endsInSeconds === undefined) {
    const key = JSON.stringify([testPackage, settings]);
    delivery = deliveries.get(key) ?? deliverPackage(testPackage, settings);
    deliveries.set(key, delivery);
  } else {
    // An import takes seconds, and the time of the delivery runs from here.
    await importedTest(testPackage);
    const endsAt = new Date(Date.now() + endsInSeconds * 1000).toISOString();
    delivery = deliverPackage(testPackage, { ...settings, ends_at: endsAt });
  }
  return startAttempt(
    await delivery,
    `candidate-${crypto.randomUUID()}`,
    pnpDocument,
  );
}

/**
 * Issues another candidate session token for `attempt`, as a launch tool
 * does when the candidate opens the attempt somewhere else.
 */
export async function issueCandidateSessionToken(
  attempt: string,
): Promise<string> {
  const issued = await manage(
    "POST",
    `/v1/attempts/${attempt}/candidate-session-tokens`,
  );
  return issued["token"] as string;
}

/** Suspends `attempt`, as a proctor does for a break. */
export async function suspendAttempt(attempt: string): Promise<void> {
  await manage("POST", `/v1/attempts/${attempt}/suspension`);
}

/** Resumes `attempt` after its suspension. */
export async function resumeAttempt(attempt: string): Promise<void> {
  await manage("POST", `/v1/attempts/${attempt}/resumption`);
}

/** Gives back the break that the suspension of `attempt` took over. */
export async function giveBreakBack(attempt: string): Promise<void> {
  await manage("POST", `/v1/attempts/${attempt}/resumption`, {
    keeps_break: true,
  });
}

/** Terminates `attempt`, which completes it, as a proctor does. */
export async function terminateAttempt(attempt: string): Promise<void> {
  await manage("POST", `/v1/attempts/${attempt}/termination`);
}

/**
 * Annuls the item that `reference` names in the test that `attempt` is of, for
 * every attempt of its delivery.
 */
export async function annulItem(
  attempt: string,
  reference: string,
): Promise<void> {
  const { delivery } = await manage("GET", `/v1/attempts/${attempt}`);
  const path = `/v1/deliveries/${String(delivery)}`;
  const { test } = await manage("GET", path);
  const { items } = await manage("GET", `/v1/content/${String(test)}`);
  const pinned = (items as { reference: string; item: string }[]).find(
    (item) => item.reference === reference,
  );
  await manage("POST", `${path}/rescoring`, {
    item: pinned?.item,
    annulled: true,
  });
}

/** The result of the completed attempt `attempt`. */
export async function attemptResult(
  attempt: string,
): Promise<Record<string, unknown>> {
  return manage("GET", `/v1/attempts/${attempt}/result`);
}
