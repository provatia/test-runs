/**
 * The attempts the Playwright tests open the host page of
 * `@provatia/browser-testing/host-page` for: of the planets test, or of
 * another test package.
 */
import {
  CandidateClient,
  type ItemKey,
  type SaveId,
} from "@provatia/kernel-client";
import { kernelUrl } from "@provatia/kernel-testing/environment";
import {
  deliverPackage,
  deliverPlanets,
  SAMPLE,
  startAttempt,
  type StartedAttempt,
  type TestPackage,
} from "@provatia/kernel-testing/management";

/** The delivery of the planets test this worker starts attempts of, once made. */
let delivery: Promise<string> | undefined;

/**
 * Starts an attempt of the planets test for a candidate named after `name`,
 * with the candidate's PNP document `pnpDocument` where one is given,
 * delivering the planets test at the worker's first attempt.
 */
export async function startPlanetsAttempt(
  name: string,
  pnpDocument?: string,
): Promise<StartedAttempt> {
  delivery ??= deliverPlanets();
  return startAttempt(
    await delivery,
    `candidate-player-${name}-${crypto.randomUUID()}`,
    pnpDocument,
  );
}

/**
 * Starts an attempt of the test of `testPackage`, in a delivery of its
 * own, for a candidate named after `name`.
 */
export async function startPackageAttempt(
  testPackage: TestPackage,
  name: string,
): Promise<StartedAttempt> {
  return startAttempt(
    await deliverPackage(testPackage),
    `candidate-player-${name}-${crypto.randomUUID()}`,
  );
}

/**
 * Starts an attempt of the sample test for a candidate named after `name`,
 * whose candidate is at its essay; its candidate session token.
 */
export async function startEssay(name: string): Promise<string> {
  const { candidateSessionToken } = await startPackageAttempt(SAMPLE, name);
  const client = await CandidateClient.connect({
    baseUrl: kernelUrl(),
    candidateSessionToken,
  });
  const { item: from } = await client.item();
  await client.move({
    save: crypto.randomUUID() as SaveId,
    from,
    move: "item",
    item: "EXTENDED_TEXT" as ItemKey,
  });
  return candidateSessionToken;
}
