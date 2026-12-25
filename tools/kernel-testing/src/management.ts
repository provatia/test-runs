/**
 * Management requests that prepare what the npm packages' tests against a
 * kernel need, made with the API credential `PROVATIA_CREDENTIAL` names to
 * the kernel `PROVATIA_URL` names, as `docs/testing.md` describes.
 */
import { testCatEngineCredentials } from "./cat-engine.ts";
import { apiCredential, kernelUrl } from "./environment.ts";
import { packageArchive } from "./package-archive.ts";
import { PLANETS_PACKAGE } from "./planets-package.ts";
import { type RequestBody, sendToKernel } from "./requests.ts";

/**
 * A content package, the QTI identifier of the test it holds, and whether
 * its adaptive sections name the test CAT engine, whose credentials its
 * deliveries then carry.
 */
export interface TestPackage {
  readonly directory: URL;
  readonly test: string;
  readonly catEngine?: true;
}

/**
 * What a candidate may see of a completed attempt, a delivery's
 * `review_policy`.
 */
export type ReviewPolicy = "none" | "responses" | "responses_and_solutions";

/** The planets package, `content/planets/`. */
export const PLANETS: TestPackage = {
  directory: PLANETS_PACKAGE,
  test: "planets",
};

/**
 * The operations package, `content/operations/`: an upload, a choice item
 * with feedback, a drawing, a media interaction, and a choice of two whose
 * responses are validated, each open to comments.
 */
export const OPERATIONS: TestPackage = {
  directory: new URL("../../../content/operations/", import.meta.url),
  test: "operations-mars",
};

/**
 * The linear test of the operations package: a test part navigated in
 * linear mode and submitted individually, of `I5`, whose responses are
 * validated, and then `I2`, so that moving on submits `I5`.
 */
export const OPERATIONS_LINEAR: TestPackage = {
  directory: OPERATIONS.directory,
  test: "operations-linear",
};

/**
 * The package of portable custom interactions, `content/portable/`: the
 * first test module's interaction, as `MOON` and as `VALIDATED`, which
 * validates responses, the second's, as `FORBIDDEN`, and the first's
 * again, as `SCORED`, whose markup prints its score.
 */
export const PORTABLE: TestPackage = {
  directory: new URL("../../../content/portable/", import.meta.url),
  test: "portable-moons",
};

/**
 * The linear test of the package of portable custom interactions: a test
 * part navigated in linear mode and submitted individually, of
 * `VALIDATED` and then `MOON`, so that moving on submits `VALIDATED`.
 */
export const PORTABLE_LINEAR: TestPackage = {
  directory: PORTABLE.directory,
  test: "portable-linear",
};

/**
 * The test of the package of portable custom interactions whose test part
 * is submitted simultaneously, of `MOON` alone.
 */
export const PORTABLE_SIMULTANEOUS: TestPackage = {
  directory: PORTABLE.directory,
  test: "portable-simultaneous",
};

/**
 * The package of the player guide's example, `content/moons/`: one item,
 * `MOONS`, whose portable custom interaction counts.
 */
export const MOONS: TestPackage = {
  directory: new URL("../../../content/moons/", import.meta.url),
  test: "moons",
};

/**
 * The companion tools package, `content/companion-tools/`: two items,
 * `ORBIT`, whose companion materials declare a scientific calculator and a
 * digital material, and `MOONS`, which declares none, as `content/README.md`
 * describes.
 */
export const COMPANION_TOOLS: TestPackage = {
  directory: new URL("../../../content/companion-tools/", import.meta.url),
  test: "companion-tools-mars",
};

/**
 * The timing package, `content/timing/`: a test part navigated in linear
 * mode, whose first section's time limit elapses 2 s after it starts, in
 * a test that has 5 minutes left 6 s after it starts.
 */
export const TIMING: TestPackage = {
  directory: new URL("../../../content/timing/", import.meta.url),
  test: "timing-planets",
};

/**
 * The adaptive package, `content/adaptive/`: one adaptive section whose
 * items the test CAT engine selects, a stage of one item and then one of
 * two, each held until `releaseStage` lets it go.
 */
export const ADAPTIVE: TestPackage = {
  directory: new URL("../../../content/adaptive/", import.meta.url),
  test: "adaptive-planets",
  catEngine: true,
};

/**
 * The sample package, `content/sample/`: an item of each standard
 * interaction and a portable custom interaction, in a test part submitted
 * individually, the twentieth, `END_ATTEMPT`, holding an end-attempt
 * interaction bound to `HINT`.
 */
export const SAMPLE: TestPackage = {
  directory: new URL("../../../content/sample/", import.meta.url),
  test: "sample",
};

/**
 * The test of the sample package whose test part is submitted
 * simultaneously, of `END_ATTEMPT` alone.
 */
export const SAMPLE_SIMULTANEOUS: TestPackage = {
  directory: SAMPLE.directory,
  test: "sample-simultaneous",
};

/**
 * The templates package, `content/templates/`, and its test: templated items, a
 * portable custom interaction that adds two template variables, a branch rule,
 * and a section whose time limit elapses 2 s after it starts.
 */
export const TEMPLATES: TestPackage = {
  directory: new URL("../../../content/templates/", import.meta.url),
  test: "templates-mars",
};

/**
 * The adaptive test of the templates package: one section, of a 600 s
 * time limit, whose items the test CAT engine selects a stage of one at a
 * time, each held until `releaseStage` lets it go, and whose outcome
 * processing records the durations of the test and of the section.
 */
export const TEMPLATES_ADAPTIVE: TestPackage = {
  directory: TEMPLATES.directory,
  test: "templates-adaptive",
  catEngine: true,
};

/** An attempt and a candidate session token for it. */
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
 * The entries of each page of the list at `path`, such as `/v1/content`,
 * read a page of 100 at a time by its cursor, as `docs/kernel-api/conventions.md`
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
 * import adds a version to each document whose QTI identifier the tenant
 * holds, so a package is imported only when the tenant holds no test of
 * that identifier.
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
 * when the tenant does not hold its test.
 */
export async function importedTest(testPackage: TestPackage): Promise<string> {
  const held = await heldTest(testPackage.test);
  if (held !== undefined) {
    return held;
  }
  const imported = await manage(
    "POST",
    "/v1/packages",
    packageArchive(testPackage.directory),
  );
  const test = (
    imported["tests"] as { id: string; qti_identifier: string }[]
  ).find(({ qti_identifier }) => qti_identifier === testPackage.test);
  if (test === undefined) {
    throw new Error(
      `${testPackage.directory.pathname} holds no test ${testPackage.test}`,
    );
  }
  return test.id;
}

/**
 * Delivers the latest version of the test of `testPackage` under
 * `reviewPolicy`, ending at `endsAt`, an RFC 3339 time, where one is given,
 * importing the package when the tenant does not hold its test.
 */
export async function deliverPackage(
  testPackage: TestPackage,
  reviewPolicy: ReviewPolicy = "none",
  endsAt?: string,
): Promise<string> {
  const test = await importedTest(testPackage);
  const { version } = (await manage("GET", `/v1/tests/${test}`)) as {
    version: number;
  };
  const delivery = await manage("POST", "/v1/deliveries", {
    test,
    test_version: version,
    review_policy: reviewPolicy,
    ...(endsAt === undefined ? {} : { ends_at: endsAt }),
    ...(testPackage.catEngine === true
      ? { cat_engine_credentials: [testCatEngineCredentials()] }
      : {}),
  });
  return delivery["id"] as string;
}

/**
 * Delivers the latest version of the repository's planets test, importing
 * the planets package when the tenant does not hold it.
 */
export function deliverPlanets(): Promise<string> {
  return deliverPackage(PLANETS);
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

/** The result of the completed attempt `attempt`. */
export async function attemptResult(
  attempt: string,
): Promise<Record<string, unknown>> {
  return manage("GET", `/v1/attempts/${attempt}/result`);
}
