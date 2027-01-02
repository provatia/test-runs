import { nextEvent } from "@provatia/browser-testing/events";
import {
  findThroughShadowRoots,
  focusedElement,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import type { ItemKey, SaveId } from "@provatia/kernel-client";
import {
  resumeAttempt,
  startAttemptOf,
  suspendAttempt,
} from "@provatia/kernel-testing/management";
import { OPERATIONS, PLANETS } from "@provatia/kernel-testing/test-packages";
import { ResponseChangedEvent } from "@provatia/player-components";
import { ENGLISH } from "@provatia/player-components/locales";
import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";
import { expect, test } from "vitest";
import { commands, userEvent } from "vitest/browser";

import { AttemptCompletedEvent } from "../../src/index.ts";
import {
  candidateClient,
  commentField,
  endTest,
  failuresOf,
  interceptRequests,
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

/** Has the pause of `attempt` reach the kernel before the next request to `path`. */
function pauseBefore(path: string, attempt: string): void {
  let isFirst = true;
  interceptRequests(
    ({ url }) => isFirst && url.endsWith(path),
    async (send) => {
      isFirst = false;
      await suspendAttempt(attempt);
      return send();
    },
  );
}

/** player/shell#Move that a pause came before */
test("a move that a pause reaches the kernel before leaves the question, is made once asked for again, and is no failure", async () => {
  const { attempt, candidateSessionToken } = await startAttemptOf(PLANETS);
  pauseBefore("/moves", attempt);
  const element = placePlayer(candidateSessionToken);
  const failures = failuresOf(element);
  const { suspended, resumed } = ENGLISH.strings.notices;
  const prompt = () => textOf(element, '[slot="prompt"]');
  await whenShown(element, '[data-choice-identifier="ChoiceB"]');
  const first = prompt();
  (await whenShown(element, '[part="next"]')).click();
  await expect.poll(() => noticesOf(element)).toEqual([suspended]);
  await resumeAttempt(attempt);
  await expect.poll(() => noticesOf(element)).toEqual([resumed]);
  expect(prompt()).toBe(first);

  // Sooner, it would pass for the second of a double press.
  await new Promise((passed) => {
    setTimeout(passed, DOUBLE_CLICK_MILLISECONDS);
  });
  (await whenShown(element, '[part="next"]')).click();
  await expect.poll(prompt).not.toBe(first);
  expect(failures).toEqual([]);
});

/** player/shell#End that a pause came before */
test.for([
  ["a test", "/end"],
  ["a linear test at its last question", "/moves"],
] as const)(
  "an end of %s that a pause reaches the kernel before comes as the test goes on, without another press",
  async ([, path]) => {
    const isLinear = path === "/moves";
    const { attempt, candidateSessionToken } = isLinear
      ? await commands.startTimedQuestion("max-time", 600)
      : await startAttemptOf(PLANETS);
    if (isLinear) {
      const client = await candidateClient(candidateSessionToken);
      for (const from of ["I1", "I2"] as ItemKey[]) {
        const save = crypto.randomUUID() as SaveId;
        await client.move({ save, from, move: "next" });
      }
    }
    pauseBefore(path, attempt);
    const element = placePlayer(candidateSessionToken);
    const failures = failuresOf(element);
    const ended = nextEvent<AttemptCompletedEvent>(
      element,
      AttemptCompletedEvent.type,
    );
    await endTest(element);
    await expect
      .poll(() => noticesOf(element))
      .toContain(ENGLISH.strings.notices.suspended);
    await resumeAttempt(attempt);
    expect((await ended).change).toBe("ended");
    expect(failures).toEqual([]);
  },
);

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
