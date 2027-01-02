import {
  findThroughShadowRoots,
  focusedElement,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import {
  resumeAttempt,
  suspendAttempt,
} from "@provatia/kernel-testing/management";
import { jsonResponse } from "@provatia/kernel-testing/responses";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import {
  LIMIT_TEST_MILLISECONDS,
  LIMIT_WAIT_MILLISECONDS,
} from "@provatia/kernel-testing/waits";
import { ProvatiaItem } from "@provatia/player-components";
import { ENGLISH, ENGLISH_LATER } from "@provatia/player-components/locales";
import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";
import { expect, onTestFinished, test, vi } from "vitest";
import { commands, userEvent } from "vitest/browser";

import { type ProvatiaPlayer, ResponseDelayedEvent } from "../../src/index.ts";
import {
  interceptRequests,
  isForItem,
  noticesOf,
  openPlayer,
  placePlayer,
  recordRequests,
  textOf,
} from "./placed-player.ts";

const WORDS = ENGLISH_LATER.submission;
const CHECK = '[part="check-answer"]';

/**
 * A player of the practice test navigated in `mode`, at its first question,
 * whose explanation comes after the last try too where `explainsLast` holds,
 * and its attempt.
 */
async function openedPractice(
  mode: "linear" | "nonlinear",
  explainsLast = true,
) {
  const { attempt, candidateSessionToken } =
    await commands.startPracticeAttempt(mode, explainsLast);
  const player = placePlayer(candidateSessionToken);
  await whenShown(player, CHECK);
  return { attempt, player };
}

/** The player of {@link openedPractice}. */
async function openPractice(
  ...given: Parameters<typeof openedPractice>
): Promise<ProvatiaPlayer> {
  return (await openedPractice(...given)).player;
}

/** Chooses `choice` in `player`. */
async function choose(player: ProvatiaPlayer, choice: string): Promise<void> {
  (await whenShown(player, `[data-choice-identifier="${choice}"]`)).click();
}

/** Presses Enter on the control `selector` finds in `element`. */
async function pressAt(element: HTMLElement, selector: string): Promise<void> {
  (await whenShown(element, selector)).focus();
  await userEvent.keyboard("{Enter}");
}

/** What the control of `player` says of the checks left. */
function left(player: ProvatiaPlayer): string | undefined {
  return textOf(player, "#left");
}

/** What the status beneath the question of `player` says. */
function said(player: ProvatiaPlayer): string | undefined {
  const submission = findThroughShadowRoots(player, "provatia-submission");
  return submission === undefined
    ? undefined
    : textOf(submission, '[role="status"]');
}

/** Asks for the hint of the question of `player` by the keyboard. */
async function askForHint(player: ProvatiaPlayer): Promise<void> {
  const hint = await whenShown(player, '[data-response-identifier="HINT"]');
  await pressAt(hint, "button");
}

/** Sees `player` show the pause of `attempt`, and ends that. */
async function endPause(
  player: ProvatiaPlayer,
  attempt: string,
): Promise<void> {
  const { suspended, resumed } = ENGLISH.strings.notices;
  await expect.poll(() => noticesOf(player)).toEqual([suspended]);
  await resumeAttempt(attempt);
  await expect.poll(() => noticesOf(player)).toEqual([resumed]);
}

/**
 * player/shell#Answer checked
 * player/shell#Last check
 * player/shell#Explanation told
 */
test("an answer checked by the keyboard brings its explanation, told with the tries left, and after the last try it is final and the next question opens", async () => {
  const player = await openPractice("linear");
  expect(left(player)).toBe(WORDS.left(2));
  await choose(player, "ChoiceB");
  await pressAt(player, CHECK);
  const explanation = "Venus follows the Sun as it sets.";
  await expect
    .poll(() => said(player))
    .toBe(`${WORDS.checked} ${explanation} ${WORDS.lastAgain}`);
  expect(textOf(player, ".qti-feedback-block")).toBe(explanation);
  expect(left(player)).toBe(WORDS.lastAgain);
  expect(focusedElement()?.getAttribute("part")).toBe("check-answer");
  await choose(player, "ChoiceA");
  await expect.poll(() => said(player)).toBe("");
  expect(left(player)).toBe(WORDS.last);
  // Sooner, it would pass for the second of a double press.
  await new Promise((passed) => {
    setTimeout(passed, DOUBLE_CLICK_MILLISECONDS);
  });
  await pressAt(player, CHECK);
  await expect.poll(() => left(player)).toBe(WORDS.final);
  const control = focusedElement();
  expect(control?.getAttribute("part")).toBe("check-answer");
  expect(control?.getAttribute("aria-disabled")).toBe("true");
  await choose(player, "ChoiceB");
  expect(
    findThroughShadowRoots(player, "input:checked")?.dataset[
      "choiceIdentifier"
    ],
  ).toBe("ChoiceA");
  (await whenShown(player, '[part="next"]')).click();
  await expect
    .poll(() => textOf(player, "#item-label"))
    .toBe("Question 2 of 3");
});

/** player/rendering#Time up while the recording of the last try ends */
test(
  "a last try whose question the time takes away while its recording is saved uses no try of the next question",
  { timeout: LIMIT_TEST_MILLISECONDS },
  async () => {
    const requests = recordRequests();
    const { candidateSessionToken } = await commands.startPracticeAttempt(
      "linear",
      true,
      10,
    );
    const player = placePlayer(candidateSessionToken);
    await choose(player, "ChoiceB");
    await pressAt(player, CHECK);
    await expect.poll(() => left(player)).toBe(WORDS.lastAgain);
    await choose(player, "ChoiceA");
    // Sooner, it would pass for the second of a double press.
    await new Promise((passed) => {
      setTimeout(passed, DOUBLE_CLICK_MILLISECONDS);
    });
    const saved = Promise.withResolvers<undefined>();
    const ending = vi
      .spyOn(ProvatiaItem.prototype, "endRecording")
      .mockReturnValueOnce(saved.promise);
    onTestFinished(() => ending.mockRestore());
    await pressAt(player, CHECK);
    await expect.poll(() => ending.mock.calls.length).toBe(1);
    await expect
      .poll(() => textOf(player, "#item-label"), {
        timeout: LIMIT_WAIT_MILLISECONDS,
      })
      .toBe("Question 2 of 3");
    saved.resolve(undefined);
    const next = await whenShown(player, '[part="next"]');
    await expect.poll(() => next.hasAttribute("aria-disabled")).toBe(false);
    expect(
      requests().filter(({ url }) => url.endsWith("/submission")),
    ).toHaveLength(1);
  },
);

/** player/shell#Same answer checked again */
test("an answer just checked is not checked again, and one being typed over it is", async () => {
  const requests = recordRequests();
  const player = await openPractice("nonlinear");
  await choose(player, "ChoiceB");
  await pressAt(player, CHECK);
  await expect.poll(() => said(player)).toContain(WORDS.checked);
  // Sooner, it would pass for the second of a double press.
  await new Promise((passed) => {
    setTimeout(passed, DOUBLE_CLICK_MILLISECONDS);
  });
  const control = await whenShown(player, CHECK);
  await pressAt(player, CHECK);
  expect(control.getAttribute("aria-disabled")).toBe("true");
  expect(left(player)).toBe(WORDS.lastAgain);
  expect(
    requests().filter(({ url }) => url.endsWith("/submission")),
  ).toHaveLength(1);
  (await whenShown(player, "provatia-choice-interaction")).dispatchEvent(
    new ResponseDelayedEvent(),
  );
  await expect.poll(() => control.hasAttribute("aria-disabled")).toBe(false);
});

/** player/shell#Answer changed while it is checked */
test("an answer changed while the check is on its way stays, and the page says that the one before it is checked", async () => {
  const player = await openPractice("nonlinear");
  await choose(player, "ChoiceB");
  const arrived = Promise.withResolvers<undefined>();
  const answered = Promise.withResolvers<undefined>();
  interceptRequests(
    ({ url }) => url.endsWith("/submission"),
    async (send) => {
      const response = await send();
      arrived.resolve(undefined);
      await answered.promise;
      return response;
    },
  );
  await pressAt(player, CHECK);
  await arrived.promise;
  await choose(player, "ChoiceA");
  answered.resolve(undefined);
  const explanation = "Venus follows the Sun as it sets.";
  await expect
    .poll(() => said(player))
    .toBe(`${WORDS.checkedBefore} ${explanation} ${WORDS.last}`);
  expect(
    findThroughShadowRoots(player, "input:checked")?.dataset[
      "choiceIdentifier"
    ],
  ).toBe("ChoiceA");
});

/**
 * player/shell#Check that a pause came before
 * player/shell#Hint that a pause came before
 */
test("a check and a hint that a pause reaches the kernel before are told as not done, use up no try, and are done once asked for again", async () => {
  const { attempt, player } = await openedPractice("nonlinear");
  let isFirst = true;
  interceptRequests(
    ({ url }) => url.endsWith("/submission"),
    async (send) => {
      if (isFirst) {
        isFirst = false;
        await suspendAttempt(attempt);
      }
      return send();
    },
  );
  await choose(player, "ChoiceB");
  await pressAt(player, CHECK);
  await expect.poll(() => said(player)).toBe(WORDS.notChecked);
  await endPause(player, attempt);
  expect(said(player)).toBe(WORDS.notChecked);
  expect(left(player)).toBe(WORDS.left(2));

  isFirst = true;
  await askForHint(player);
  await expect.poll(() => said(player)).toBe(WORDS.notDone);
  await endPause(player, attempt);
  // Sooner, it would pass for the second of a double press.
  await new Promise((passed) => {
    setTimeout(passed, DOUBLE_CLICK_MILLISECONDS);
  });
  await askForHint(player);
  await expect.poll(() => said(player)).toBe("It is the brightest of them.");
  await pressAt(player, CHECK);
  await expect.poll(() => said(player)).toContain(WORDS.checked);
  expect(left(player)).toBe(WORDS.lastAgain);
});

/** player/shell#Feedback that a pause holds back */
test("a check that the kernel made just before a pause brings its explanation once the test goes on", async () => {
  const { attempt, player } = await openedPractice("nonlinear");
  interceptRequests(
    ({ url }) => url.endsWith("/submission"),
    async (send) => {
      const response = await send();
      await suspendAttempt(attempt);
      return response;
    },
  );
  await choose(player, "ChoiceB");
  await pressAt(player, CHECK);
  await expect
    .poll(() => noticesOf(player))
    .toEqual([ENGLISH.strings.notices.suspended]);
  expect(said(player)).toBe("");
  await endPause(player, attempt);
  await expect
    .poll(() => said(player))
    .toBe(
      `${WORDS.checked} Venus follows the Sun as it sets. ${WORDS.lastAgain}`,
    );
});

/** player/shell#Check that would show nothing more */
test("a check that would show nothing more is not offered, and the question has the focus and takes another answer", async () => {
  const player = await openPractice("nonlinear", false);
  await choose(player, "ChoiceB");
  await pressAt(player, CHECK);
  const explanation = "Venus follows the Sun as it sets.";
  await expect.poll(() => said(player)).toBe(`${WORDS.checked} ${explanation}`);
  expect(findThroughShadowRoots(player, CHECK)).toBeUndefined();
  expect(left(player)).toBeUndefined();
  await expect
    .poll(() => player.shadowRoot?.activeElement?.getAttribute("part"))
    .toBe("item");
  await choose(player, "ChoiceA");
  await expect.poll(() => said(player)).toBe("");
  expect(
    findThroughShadowRoots(player, "input:checked")?.dataset[
      "choiceIdentifier"
    ],
  ).toBe("ChoiceA");
});

/** player/shell#Question without feedback */
test("a question without feedback offers no check, and its answer can be changed once the candidate comes back to it", async () => {
  const player = await openPractice("nonlinear");
  const goTo = async (control: string, label: string) => {
    (await whenShown(player, `[part="${control}"]`)).click();
    await expect.poll(() => textOf(player, "#item-label")).toBe(label);
  };
  await goTo("next", "Question 2 of 3");
  await choose(player, "ChoiceA");
  expect(findThroughShadowRoots(player, CHECK)).toBeUndefined();
  await goTo("next", "Question 3 of 3");
  await goTo("previous", "Question 2 of 3");
  await choose(player, "ChoiceB");
  await expect
    .poll(
      () =>
        findThroughShadowRoots(player, "input:checked")?.dataset[
          "choiceIdentifier"
        ],
    )
    .toBe("ChoiceB");
  expect(left(player)).toBeUndefined();
});

/** player/shell#Check without an answer */
test("a check asked for at a question without an answer submits nothing, and says that it needs one first", async () => {
  const requests = recordRequests();
  const player = await openPractice("nonlinear");
  await pressAt(player, CHECK);
  await expect
    .poll(() => noticesOf(player))
    .toEqual([ENGLISH.strings.notices.held]);
  expect(left(player)).toBe(WORDS.left(2));
  expect(requests().filter(({ url }) => url.endsWith("/submission"))).toEqual(
    [],
  );
});

/** player/shell#Hint told */
test("a hint asked for by the keyboard is told, uses up no try, and its button keeps the focus", async () => {
  const player = await openPractice("nonlinear");
  await askForHint(player);
  await expect.poll(() => said(player)).toBe("It is the brightest of them.");
  await expect
    .poll(() => focusedElement()?.textContent.trim())
    .toBe("Show hint");
  expect(left(player)).toBe(WORDS.left(2));
});

/** player/shell#Hint in a dialog */
test("a hint that opens in a dialog gives the focus back to its button as it closes", async () => {
  interceptRequests(isForItem, async (send) => {
    const view = (await (await send()).json()) as { markup: string };
    return jsonResponse({
      ...view,
      markup: view.markup.replace(
        /<qti-feedback-block[^]*?<\/qti-feedback-block>([^]*?<\/qti-item-body>)/,
        '$1<qti-modal-feedback outcome-identifier="SHOWN" identifier="HINTED" show-hide="show"><qti-content-body><p>It is bright.</p></qti-content-body></qti-modal-feedback>',
      ),
    });
  });
  const player = await openPractice("nonlinear");
  await askForHint(player);
  await pressAt(player, '[part="feedback-close"]');
  await expect
    .poll(() => focusedElement()?.textContent.trim())
    .toBe("Show hint");
});

/** player/shell#Part that submits its items together */
test("a part that submits its items together has no control that checks an answer", async () => {
  interceptRequests(isForItem, async (send) => {
    const view = (await (await send()).json()) as object;
    return jsonResponse({ ...view, submission_mode: "simultaneous" });
  });
  const player = await openPlayer(PLANETS);
  await choose(player, "ChoiceB");
  await expect
    .poll(() => textOf(player, '[part="status"]'))
    .toBe(ENGLISH.strings.save.saved);
  expect(findThroughShadowRoots(player, "provatia-submission")).toBeUndefined();
});
