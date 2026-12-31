/**
 * The attempt opened again with a new candidate session token, after the kernel
 * has refused the one before, as once another tab has taken the attempt.
 */
import { whenShown } from "@provatia/browser-testing/shadow-roots";
import type { SaveId } from "@provatia/kernel-client";
import {
  issueCandidateSessionToken,
  startAttemptOf,
} from "@provatia/kernel-testing/management";
import { jsonResponse } from "@provatia/kernel-testing/responses";
import { OPERATIONS, PLANETS } from "@provatia/kernel-testing/test-packages";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import type { ProvatiaPlayer } from "../../src/index.ts";
import {
  candidateClient,
  failuresOf,
  interceptRequests,
  noticesOf,
  placePlayer,
} from "./placed-player.ts";

/**
 * Has the kernel refuse the candidate session token of each request to a path
 * that ends in `path` until the function returned is called.
 */
function refuseTokenAt(path: string): () => void {
  let isRefused = true;
  interceptRequests(
    ({ method, url }) => isRefused && method !== "GET" && url.endsWith(path),
    () =>
      Promise.resolve(
        jsonResponse(
          {
            type: "about:blank",
            title: "Unauthorized",
            status: 401,
            code: "unauthenticated",
            detail: "the candidate session token has been replaced",
          },
          401,
          "application/problem+json",
        ),
      ),
  );
  return () => {
    isRefused = false;
  };
}

/** The field of the comment that `element` shows, once shown. */
async function commentField(
  element: ProvatiaPlayer,
): Promise<HTMLTextAreaElement> {
  const comment = await whenShown(element, "provatia-comment");
  return (await whenShown(comment, '[part="field"]')) as HTMLTextAreaElement;
}

/** player/shell#Comment typed as the candidate session token is refused */
test.each([
  [
    "the player is given a new one",
    (element: ProvatiaPlayer, token: string) => {
      element.token = token;
      return element;
    },
  ],
  [
    "another player takes its place",
    (element: ProvatiaPlayer, token: string) => {
      element.remove();
      return placePlayer(token);
    },
  ],
])(
  "a comment is saved that was typed as the kernel refused the candidate session token, once %s",
  async (_, goOn) => {
    const { attempt, candidateSessionToken } = await startAttemptOf(OPERATIONS);
    const allow = refuseTokenAt("/comment");
    const element = placePlayer(candidateSessionToken);
    const failures = failuresOf(element);
    await userEvent.click(await commentField(element));
    await userEvent.keyboard("The picture");
    (await whenShown(element, '[part="save"]')).click();
    await expect.poll(() => failures).toMatchObject([{ status: 401 }]);
    await userEvent.keyboard(" is missing");
    allow();
    const token = await issueCandidateSessionToken(attempt);
    const shown = goOn(element, token);
    await expect
      .poll(async () => (await commentField(shown)).value)
      .toBe("The picture is missing");
    const { comment } = await (await candidateClient(token)).item();
    expect(comment).toBe("The picture is missing");
  },
);

/**
 * Types "The picture" and then " is missing" into the comment of a player whose
 * session token is refused as the first is saved, has another page of the
 * attempt save `written` meanwhile, and gives the player a new token. Resolves
 * with the player and a client of the candidate API.
 */
async function commentedElsewhere(written: string) {
  const { attempt, candidateSessionToken } = await startAttemptOf(OPERATIONS);
  const allow = refuseTokenAt("/comment");
  const element = placePlayer(candidateSessionToken);
  const failures = failuresOf(element);
  await userEvent.click(await commentField(element));
  await userEvent.keyboard("The picture");
  (await whenShown(element, '[part="save"]')).click();
  await expect.poll(() => failures).toMatchObject([{ status: 401 }]);
  await userEvent.keyboard(" is missing");
  allow();
  const token = await issueCandidateSessionToken(attempt);
  const client = await candidateClient(token);
  const { item, revision } = await client.item();
  await client.comment(item, {
    save: crypto.randomUUID() as SaveId,
    revision,
    comment: written,
  });
  element.token = token;
  await whenShown(element, "provatia-comment");
  return { element, client };
}

/** player/shell#Comment written in another window since */
test("a comment typed as the candidate session token was refused gives way to the one written in another window since, and is told of", async () => {
  const { element, client } = await commentedElsewhere("Both are right");
  await expect
    .poll(() => noticesOf(element))
    .toEqual([
      "What you last wrote in your comment on question 1 was not saved, because the comment was also changed on another device or in another window. What was saved there is kept.",
    ]);
  const field = await commentField(element);
  expect(field.value).toBe("Both are right");
  expect((await client.item()).comment).toBe("Both are right");

  await userEvent.fill(field, "Both are right, and the picture is missing");
  (await whenShown(element, '[part="save"]')).click();
  await expect.poll(() => noticesOf(element)).toEqual([]);
});

test("a comment typed as the candidate session token was refused is saved where the kernel has what was typed before it", async () => {
  const { element, client } = await commentedElsewhere("The picture");
  await expect
    .poll(async () => (await client.item()).comment)
    .toBe("The picture is missing");
  expect(noticesOf(element)).toEqual([]);
});

/** player/attempt-controller#New candidate session token on a device that is full */
test("an answer that the device did not take is saved with the next candidate session token, and stays on screen", async () => {
  const { attempt, candidateSessionToken } = await startAttemptOf(PLANETS);
  const allow = refuseTokenAt("/responses");
  const element = placePlayer(candidateSessionToken);
  const failures = failuresOf(element);
  const choice = await whenShown(element, "[data-choice-identifier]");
  const putting = vi
    .spyOn(IDBObjectStore.prototype, "put")
    .mockImplementation(() => {
      throw new DOMException("the disk is full", "QuotaExceededError");
    });
  onTestFinished(() => putting.mockRestore());
  await userEvent.click(choice);
  await expect
    .poll(() => failures)
    .toEqual(
      expect.arrayContaining([expect.objectContaining({ status: 401 })]),
    );
  allow();
  const token = await issueCandidateSessionToken(attempt);
  element.token = token;
  const client = await candidateClient(token);
  await expect
    .poll(async () => (await client.item()).responses)
    .toMatchObject({
      RESPONSE: { base: { identifier: choice.dataset["choiceIdentifier"] } },
    });
  const chosen = await whenShown(
    element,
    "input[data-choice-identifier]:checked",
  );
  expect(chosen.dataset["choiceIdentifier"]).toBe(
    choice.dataset["choiceIdentifier"],
  );
});
