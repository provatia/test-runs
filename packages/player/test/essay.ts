import {
  CandidateClient,
  type ItemKey,
  type SaveId,
} from "@provatia/kernel-client";
import { kernelUrl } from "@provatia/kernel-testing/environment";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { SAMPLE } from "@provatia/kernel-testing/test-packages";

/**
 * Starts an attempt of the sample test whose candidate is at its essay; its
 * candidate session token.
 */
export async function startEssay(): Promise<string> {
  const { candidateSessionToken } = await startAttemptOf(SAMPLE);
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
