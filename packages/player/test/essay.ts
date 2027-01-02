import {
  CandidateClient,
  type ItemKey,
  type SaveId,
} from "@provatia/kernel-client";
import { kernelUrl } from "@provatia/kernel-testing/environment";
import {
  startAttemptOf,
  type StartedAttempt,
} from "@provatia/kernel-testing/management";
import { SAMPLE } from "@provatia/kernel-testing/test-packages";

/**
 * Starts an attempt of the sample test, delivered as `opening` says, whose
 * candidate is at its essay.
 */
export async function startEssay(
  opening?: Parameters<typeof startAttemptOf>[1],
): Promise<StartedAttempt> {
  const started = await startAttemptOf(SAMPLE, opening);
  const { candidateSessionToken } = started;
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
  return started;
}
