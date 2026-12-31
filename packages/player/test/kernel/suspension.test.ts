import {
  findThroughShadowRoots,
  focusedElement,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import {
  resumeAttempt,
  startAttemptOf,
  suspendAttempt,
} from "@provatia/kernel-testing/management";
import { OPERATIONS, PLANETS } from "@provatia/kernel-testing/test-packages";
import { ResponseChangedEvent } from "@provatia/player-components";
import { ENGLISH } from "@provatia/player-components/locales";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import "../../src/index.ts";
import {
  candidateClient,
  commentField,
  noticesOf,
  placePlayer,
  recordRequests,
  textOf,
} from "./placed-player.ts";

/** player/shell#Suspended attempt */
test("while a client suspends the attempt, the player shows it suspended, records no response for a click, and resumes at the same item", async () => {
  const { attempt, candidateSessionToken } = await startAttemptOf(PLANETS);
  const requests = recordRequests();
  const element = placePlayer(candidateSessionToken);
  const notices = () => noticesOf(element);
  await whenShown(element, '[data-choice-identifier="ChoiceB"]');
  const next = await whenShown(element, '[part="next"]');
  next.focus();

  await suspendAttempt(attempt);
  await expect.poll(notices).toEqual([ENGLISH.strings.notices.suspended]);
  // The move stays where the focus is, unavailable.
  expect(next.getAttribute("aria-disabled")).toBe("true");
  expect(focusedElement()).toBe(next);
  const choice = findThroughShadowRoots(
    element,
    '[data-choice-identifier="ChoiceB"]',
  ) as HTMLInputElement;
  // An interaction reports a response as the click is handled, so a click
  // that reports none leaves the player nothing to save later.
  const reported: ResponseChangedEvent[] = [];
  element.addEventListener(ResponseChangedEvent.type, (event) => {
    reported.push(event);
  });
  expect(choice.getAttribute("aria-disabled")).toBe("true");
  // The pointer presses it all the same, which Playwright would wait with.
  await userEvent.click(choice, { force: true });
  expect(choice.checked).toBe(false);
  expect(reported).toEqual([]);

  await resumeAttempt(attempt);
  await expect.poll(notices).toEqual([ENGLISH.strings.notices.resumed]);
  const resumed = await whenShown(
    element,
    '[data-choice-identifier="ChoiceB"]',
  );
  expect(textOf(element, '[slot="prompt"]')).toBe(
    "Which planet is known as the red planet?",
  );
  expect((resumed as HTMLInputElement).checked).toBe(false);
  expect(resumed.getAttribute("aria-disabled")).toBeNull();
  expect(
    requests().filter(
      ({ method, url }) => method === "POST" && url.endsWith("/responses"),
    ),
  ).toEqual([]);
  expect(next.getAttribute("aria-disabled")).toBeNull();
});

/** player/shell#Comment left in its field while the attempt is suspended */
test("a comment being written as a client suspends the attempt is in the kernel before the player says that the answers are kept", async () => {
  const { attempt, candidateSessionToken } = await startAttemptOf(OPERATIONS);
  const element = placePlayer(candidateSessionToken);
  await userEvent.click(await commentField(element));
  await userEvent.keyboard("The picture is missing");
  await suspendAttempt(attempt);
  await expect
    .poll(() => noticesOf(element))
    .toEqual([ENGLISH.strings.notices.suspended]);
  element.remove();
  await resumeAttempt(attempt);
  const { comment } = await (
    await candidateClient(candidateSessionToken)
  ).item();
  expect(comment).toBe("The picture is missing");
});
