/**
 * The test CAT engine, `tools/provatia-test-cat-engine`, at the address
 * `PROVATIA_TEST_CAT_ENGINE_URL` names: the credentials it takes, and the stage
 * or the failure a test has it send.
 */
import { testCatEngineUrl } from "./environment.ts";

/**
 * Timeout of a request to a control endpoint of the test CAT engine, which
 * answers at once.
 */
const CONTROL_TIMEOUT_MILLISECONDS = 10_000;

/**
 * The CAT engine credentials of a delivery whose sections the test CAT
 * engine selects: the client and secret the engine registered, which
 * `tools/provatia-test-cat-engine/src/engine.rs` fixes.
 */
export function testCatEngineCredentials(): {
  readonly engine: string;
  readonly client_id: string;
  readonly client_secret: string;
  readonly token_endpoint: string;
} {
  const engine = testCatEngineUrl();
  return {
    engine,
    client_id: "test-cat-client",
    client_secret: "s3cr3t+key/9",
    token_endpoint: `${engine}token`,
  };
}

/** An operation of the CAT 1.0 REST binding that answers with a stage. */
export type StageOperation = "createSession" | "submitResults";

/**
 * Sends `body`, if any, to the control endpoint `path` of the test CAT
 * engine, which answers at once; throws when the engine refuses it.
 */
async function controlEngine(path: string, body?: object): Promise<void> {
  const url = new URL(path, testCatEngineUrl());
  const response = await fetch(url, {
    method: "POST",
    signal: AbortSignal.timeout(CONTROL_TIMEOUT_MILLISECONDS),
    ...(body === undefined
      ? {}
      : {
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(body),
        }),
  });
  if (!response.ok) {
    throw new Error(
      `POST ${url.href} was answered with status ${response.status}`,
    );
  }
}

/**
 * Lets the test CAT engine send one stage it holds for a section configured
 * with `held`, the answer to `operation`, or the next it holds; throws when
 * the engine refuses the release.
 */
export function releaseStage(operation: StageOperation): Promise<void> {
  return controlEngine(`operations/${operation}/release`);
}

/**
 * Has the test CAT engine answer its next request of `operation` with
 * `status`, an error, changing nothing, as an engine in an outage does; an
 * answer the section holds is held all the same, until a release.
 */
export function failEngineCall(
  operation: StageOperation,
  status: number,
): Promise<void> {
  return controlEngine(`operations/${operation}/injections`, { status });
}
