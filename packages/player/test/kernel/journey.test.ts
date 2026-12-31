/**
 * The way of a candidate through a test in the player: the list of questions,
 * the flags, the page before the end, and going on without a connection.
 */
import {
  findThroughShadowRoots,
  focusedElement,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import { nextEvent } from "@provatia/browser-testing/events";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import {
  OPERATIONS_LINEAR,
  PLANETS,
  SAMPLE,
} from "@provatia/kernel-testing/test-packages";
import { jsonResponse } from "@provatia/kernel-testing/responses";
import type { ResponseId } from "@provatia/kernel-client";
import { MediaPlayedEvent, ProvatiaItem } from "@provatia/player-components";
import { ENGLISH, ENGLISH_LATER } from "@provatia/player-components/locales";
import { expect, test, vi } from "vitest";
import { commands } from "vitest/browser";

import { AttemptLoadedEvent, type ProvatiaPlayer } from "../../src/index.ts";
import {
  candidateClient,
  checkAnswers,
  endTest,
  interceptRequests,
  isForItem,
  noticesOf,
  openPlayer,
  placePlayer,
  recordRequests,
  type SentRequest,
  textOf,
} from "./placed-player.ts";
import { shownTexts } from "./words.ts";

/** The English words of the player. */
const { strings: STRINGS } = ENGLISH;

/** Waits until `player` shows the question `prompt`, which it then shows. */
async function expectQuestion(
  player: ProvatiaPlayer,
  prompt: string,
): Promise<void> {
  await expect.poll(() => textOf(player, '[slot="prompt"]')).toBe(prompt);
}

/** Presses what `selector` finds in `player`, once it is shown. */
async function press(player: ProvatiaPlayer, selector: string): Promise<void> {
  (await whenShown(player, selector)).click();
}

/** What the list of questions of `player` says of each, once it is open. */
async function questionsOf(player: ProvatiaPlayer): Promise<(string | null)[]> {
  await press(player, '[part="place"]');
  const list = await whenShown(player, '[part="list"]');
  const questions = [...list.querySelectorAll("li button")].map((question) =>
    question.getAttribute("aria-label"),
  );
  await press(player, '[part="place"]');
  return questions;
}

/** Answers the question on screen with `choice`, and waits until it is saved. */
async function answer(player: ProvatiaPlayer, choice: string): Promise<void> {
  await press(player, `[data-choice-identifier="${choice}"]`);
  await expect
    .poll(() => textOf(player, '[part="status"]'))
    .toBe(STRINGS.save.saved);
}

/** player/shell#Question opened from the list */
test("a question chosen in the list is shown, with the focus on it, and the list is closed", async () => {
  const player = await openPlayer(PLANETS);
  await press(player, '[part="place"]');
  await press(player, '[data-item="I3"]');
  await expectQuestion(player, "Which planet is called the morning star?");
  expect(findThroughShadowRoots(player, '[part="list"]')).toBeUndefined();
  await expect.poll(() => focusedElement()?.getAttribute("part")).toBe("item");
  expect(textOf(player, "#item-label")).toBe(
    STRINGS.progress.place({ first: 3, last: 3 }, 3),
  );
});

/** player/accessibility#Question chosen from the list over a slow network */
test("until the kernel answers, a question chosen in the list leaves the focus on what opened it, and takes it then", async () => {
  const answered = Promise.withResolvers<undefined>();
  interceptRequests(
    ({ url }) => url.endsWith("/moves"),
    async (send) => {
      await answered.promise;
      return send();
    },
  );
  const player = await openPlayer(PLANETS);
  const focused = () => focusedElement()?.getAttribute("part");
  await press(player, '[part="place"]');
  await press(player, '[data-item="I3"]');
  await expect.poll(focused).toBe("place");
  answered.resolve(undefined);
  await expectQuestion(player, "Which planet is called the morning star?");
  await expect.poll(focused).toBe("item");
});

/** player/accessibility#Question whose code still loads */
test("each question takes the focus once its words are there, also the first of its kind, whose code still loads", async () => {
  const player = await openPlayer(SAMPLE);
  const item = () => {
    const shown = findThroughShadowRoots(player, "provatia-item") as
      ProvatiaItem | undefined;
    if (shown === undefined) {
      throw new Error("the player shows no question");
    }
    return shown;
  };
  const arrivals: string[][] = [];
  player.shadowRoot?.addEventListener("focusin", () => {
    if (focusedElement()?.matches('[part="item"]')) {
      arrivals.push(shownTexts(item()));
    }
  });
  for (const count of [1, 2, 3, 4, 5, 6]) {
    const next = await whenShown(player, '[part="next"]');
    next.focus();
    next.click();
    await expect.poll(() => arrivals.length).toBe(count);
    await item().updateComplete;
    expect(arrivals.at(-1)).toEqual(shownTexts(item()));
  }
});

/** player/accessibility#Candidate faster than the code of a question */
test("a question whose words come late leaves the focus where the candidate has put it meanwhile", async () => {
  const player = await openPlayer(SAMPLE);
  await whenShown(player, "provatia-item");
  const label = textOf(player, "#item-label");
  let come: ((isComplete: boolean) => void) | undefined;
  const complete = vi
    .spyOn(ProvatiaItem.prototype, "updateComplete", "get")
    .mockReturnValue(
      new Promise((resolve) => {
        come = resolve;
      }),
    );
  try {
    await press(player, '[part="next"]');
    await expect.poll(() => textOf(player, "#item-label")).not.toBe(label);
    const place = await whenShown(player, '[part="place"]');
    place.focus();
    come?.(true);
    await new Promise(requestAnimationFrame);
    expect(focusedElement()).toBe(place);
  } finally {
    complete.mockRestore();
  }
});

/** player/shell#Question handed in for good */
test("a question that may not be reviewed gives way, once it is handed in and on coming back, to the words that say so, and the list says that it is answered", async () => {
  const { candidateSessionToken } = await commands.startUnreviewableQuestion();
  const player = placePlayer(candidateSessionToken);
  await expectQuestion(player, "Which planet is called the evening star?");
  await answer(player, "ChoiceA");
  const done = await whenShown(player, '[data-response-identifier="DONE"]');
  (await whenShown(done, "button")).click();
  const isHandedIn = async () => {
    await expect
      .poll(() => textOf(player, ".state"))
      .toBe(STRINGS.player.handedIn);
    await expect
      .poll(() => findThroughShadowRoots(player, '[slot="prompt"]'))
      .toBeUndefined();
    await expect
      .poll(() => focusedElement()?.getAttribute("part"))
      .toBe("item");
  };
  await isHandedIn();
  expect(await questionsOf(player)).toEqual([
    "Question 1, answered",
    "Question 2, not answered",
    "Question 3, not answered",
  ]);

  await press(player, '[part="next"]');
  await expect
    .poll(() => textOf(player, '[slot="prompt"]'))
    .not.toBeUndefined();
  expect(textOf(player, ".state")).toBe("");
  await press(player, '[part="previous"]');
  await isHandedIn();
});

/**
 * player/shell#List after a reload
 * player/shell#Save state of a question answered before
 */
test("the list says what is answered as the kernel knows it, on a device that has seen none of it", async () => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  const first = placePlayer(candidateSessionToken);
  await answer(first, "ChoiceB");
  await press(first, '[part="next"]');
  await expectQuestion(first, "Which planet is the largest?");
  first.remove();

  const second = placePlayer(candidateSessionToken);
  await expectQuestion(second, "Which planet is the largest?");
  expect(textOf(second, '[part="status"]')).toBe("");
  expect(await questionsOf(second)).toEqual([
    "Question 1, answered",
    "Question 2, not answered",
    "Question 3, not answered",
  ]);
  await press(second, '[part="previous"]');
  await expect
    .poll(() => textOf(second, '[part="status"]'))
    .toBe(STRINGS.save.saved);
});

/** player/rendering#Answer cleared */
test("a question whose answer the candidate clears is not answered in the list, here and on another device", async () => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  const first = placePlayer(candidateSessionToken);
  await answer(first, "ChoiceB");
  expect((await questionsOf(first))[0]).toBe("Question 1, answered");
  await press(first, ".clear");
  await expect
    .poll(async () => (await questionsOf(first))[0])
    .toBe("Question 1, not answered");
  await expect
    .poll(() => textOf(first, '[part="status"]'))
    .toBe(STRINGS.save.saved);
  first.remove();

  const second = placePlayer(candidateSessionToken);
  expect((await questionsOf(second))[0]).toBe("Question 1, not answered");
});

/**
 * player/shell#Flag over a reload
 * player/shell#Flags of an attempt that ended
 */
test("a flag is kept on the device until the attempt ends", async () => {
  const { attempt, candidateSessionToken } = await startAttemptOf(PLANETS);
  const kept = () => localStorage.getItem("provatia-kept");
  const first = placePlayer(candidateSessionToken);
  await press(first, '[part="flag"]');
  expect((await questionsOf(first))[0]).toBe(
    "Question 1, not answered, flagged",
  );
  first.remove();

  const second = placePlayer(candidateSessionToken);
  expect((await questionsOf(second))[0]).toBe(
    "Question 1, not answered, flagged",
  );
  const held = kept();
  if (held === null) {
    throw new Error("the device keeps no flag");
  }
  expect(held).toContain(attempt);
  await endTest(second);
  await expect.poll(kept).toBeNull();
  second.remove();

  // As of an attempt that ended on another device, or with the page closed.
  localStorage.setItem("provatia-kept", held);
  await nextEvent(placePlayer(candidateSessionToken), AttemptLoadedEvent.type);
  expect(kept()).toBeNull();
});

/** player/shell#Back from the page before the end */
test("the page before the end takes the focus and gives it back to the question, whose answer stays, and the attempt goes on", async () => {
  const requests = recordRequests();
  const player = await openPlayer(PLANETS);
  await answer(player, "ChoiceB");
  const page = await checkAnswers(player);
  expect(textOf(page, "h2")).toBe(ENGLISH_LATER.check.open(2, 0));
  expect(focusedElement()?.localName).toBe("h2");
  expect(
    findThroughShadowRoots(player, "provatia-item")?.checkVisibility(),
  ).toBe(false);
  await press(player, '[part="back"]');
  await expect.poll(() => focusedElement()?.getAttribute("part")).toBe("item");
  expect(
    findThroughShadowRoots(player, "input:checked")?.dataset[
      "choiceIdentifier"
    ],
  ).toBe("ChoiceB");
  expect(requests().filter(({ url }) => /\/(?:end|moves)$/.test(url))).toEqual(
    [],
  );
});

/** player/shell#Last question of a linear test */
test("at the last question of a linear test, only the page before the end ends it", async () => {
  const { candidateSessionToken } = await startAttemptOf(OPERATIONS_LINEAR);
  const first = placePlayer(candidateSessionToken);
  for (const choice of ["ChoiceA", "ChoiceB"]) {
    await press(first, `[data-choice-identifier="${choice}"]`);
  }
  await press(first, '[part="next"]');
  await expectQuestion(first, "Which planet is known as the red planet?");
  first.remove();

  const player = placePlayer(candidateSessionToken);
  await expectQuestion(player, "Which planet is known as the red planet?");
  // No question follows from which one could not come back.
  expect(noticesOf(player)).toEqual([]);
  expect(findThroughShadowRoots(player, '[part="next"]')).toBeUndefined();
  const page = await checkAnswers(player);
  expect(textOf(page, "h2")).toBe(ENGLISH_LATER.check.lastUnanswered);
  (await whenShown(page, '[part="end-test"]')).click();
  await expect
    .poll(() => textOf(player, ".over"))
    .toBe(`${STRINGS.player.over.ended} ${STRINGS.player.allSaved}`);
  // Holding no question, the region is not named as one.
  expect(
    findThroughShadowRoots(player, 'section[part="item"]')?.hasAttribute(
      "aria-labelledby",
    ),
  ).toBe(false);
});

/** A view of the item, which `send` gets, as of a part navigated in linear mode. */
async function linearView(
  send: () => Promise<Response>,
  moves: object = {},
): Promise<object> {
  const view = (await (await send()).json()) as { moves: object };
  return {
    ...view,
    moves: { ...view.moves, items: [], answered: [], ...moves },
  };
}

test("the count and the list leave out what the kernel names as holding no interaction", async () => {
  interceptRequests(isForItem, async (send) => {
    const view = (await (await send()).json()) as { moves: object };
    return jsonResponse({
      ...view,
      moves: { ...view.moves, without_interaction: ["I1"] },
    });
  });
  const player = await openPlayer(PLANETS);
  await expectQuestion(player, "Which planet is known as the red planet?");
  expect(textOf(player, '[part="tally"]')).toBe("0 answered, 2 not");
  expect(await questionsOf(player)).toEqual([
    "Question 1",
    "Question 2, not answered",
    "Question 3, not answered",
  ]);
});

test("the list shows the labels the kernel gives of answered questions, and of the question on screen those it gave with the last save", async () => {
  // The kernel gives labels where the choices have them, which the planets
  // test's do not.
  const isForSave = ({ method, url }: SentRequest) =>
    method === "POST" && url.endsWith("/responses");
  interceptRequests(
    (request) => isForItem(request) || isForSave(request),
    async (send, request) => {
      const answer = (await (await send()).json()) as { moves: object };
      return jsonResponse(
        isForSave(request)
          ? { ...answer, chosen_labels: ["B"] }
          : {
              ...answer,
              moves: {
                ...answer.moves,
                answered: ["I2"],
                chosen_labels: { I1: ["A"], I2: ["C"] },
              },
            },
      );
    },
  );
  const player = await openPlayer(PLANETS);
  await expectQuestion(player, "Which planet is known as the red planet?");
  expect(await questionsOf(player)).toEqual([
    "Question 1, not answered",
    "Question 2, answered with C",
    "Question 3, not answered",
  ]);
  await answer(player, "ChoiceB");
  expect(await questionsOf(player)).toEqual([
    "Question 1, answered with B",
    "Question 2, answered with C",
    "Question 3, not answered",
  ]);
});

/**
 * player/shell#Next without an answer in a linear part
 * player/shell#Question of a linear part
 */
test("a question of a linear part is passed over only from the page that says it is not answered", async () => {
  interceptRequests(isForItem, async (send) =>
    jsonResponse(await linearView(send)),
  );
  const player = await openPlayer(PLANETS);
  await whenShown(player, '[part="numbers"]');
  expect(textOf(player, '[part="numbers"]')).toBe("1 of 3");
  expect(textOf(player, "#item-label")).toBe("Question 1 of 3");
  expect(findThroughShadowRoots(player, '[part="place"]')).toBeUndefined();
  await press(player, '[part="next"]');
  const page = await whenShown(
    player,
    '[part="check"] > provatia-answer-check',
  );
  expect(textOf(page, "h2")).toBe(ENGLISH_LATER.check.lastUnanswered);
  await expect.poll(() => focusedElement()?.localName).toBe("h2");
  // The page says it, so that nothing is said twice.
  expect(noticesOf(player)).toEqual([]);
  await press(player, '[part="go-on"]');
  await expectQuestion(player, "Which planet is the largest?");
  await expect.poll(() => focusedElement()?.getAttribute("part")).toBe("item");
});

/**
 * player/shell#Question listened to and passed over
 * player/shell#Recordings alone
 */
test("a question whose recording was played and no option chosen is passed over only from the page that says it is not answered, and an item of recordings alone is answered by the play of one", async () => {
  const { candidateSessionToken } = await commands.startListeningAttempt();
  const player = placePlayer(candidateSessionToken);
  const play = () =>
    player.dispatchEvent(new MediaPlayedEvent("PLAYS" as ResponseId, 1));
  await expectQuestion(player, "How many tones did you hear?");
  play();
  await press(player, '[part="next"]');
  const page = await whenShown(
    player,
    '[part="check"] > provatia-answer-check',
  );
  expect(textOf(page, "h2")).toBe(ENGLISH_LATER.check.lastUnanswered);
  await press(player, '[part="go-on"]');
  await expectQuestion(player, "Listen to the tone.");
  play();
  await press(player, '[part="next"]');
  await expectQuestion(player, "Which planet is called the morning star?");
});

/** player/shell#Hint read and the question left */
test("a question whose hint was asked for is not answered in the list until its candidate answers it", async () => {
  const { candidateSessionToken } = await commands.startPracticeAttempt();
  const player = placePlayer(candidateSessionToken);
  const hint = await whenShown(player, '[data-response-identifier="HINT"]');
  (await whenShown(hint, "button")).click();
  await expect
    .poll(() => textOf(player, ".qti-feedback-block"))
    .toBe("It is the brightest of them.");
  expect(await questionsOf(player)).toEqual([
    "Question 1, not answered",
    "Question 2, not answered",
    "Question 3, not answered",
  ]);
});

test("a question whose answer is cleared after its hint was asked for is not answered in the list", async () => {
  const { candidateSessionToken } = await commands.startPracticeAttempt();
  const player = placePlayer(candidateSessionToken);
  await press(player, "[data-choice-identifier]");
  const hint = await whenShown(player, '[data-response-identifier="HINT"]');
  (await whenShown(hint, "button")).click();
  await expect
    .poll(() => textOf(player, ".qti-feedback-block"))
    .toBe("It is the brightest of them.");
  expect((await questionsOf(player))[0]).toBe("Question 1, answered");
  await press(player, ".clear");
  expect((await questionsOf(player))[0]).toBe("Question 1, not answered");
});

test("the questions of the item on screen are counted from its answers, its plays left out, before the kernel tells of them", async () => {
  interceptRequests(isForItem, async (send) => {
    const view = (await (await send()).json()) as {
      item: string;
      moves: object;
    };
    return jsonResponse({
      ...view,
      last_number: 2,
      test_part_last_number: 2,
      moves: {
        ...view.moves,
        items: [view.item],
        first_number: 1,
        questions: { [view.item]: { count: 2, answered: 0 } },
      },
    });
  });
  const { candidateSessionToken } = await commands.startListeningAttempt();
  const player = placePlayer(candidateSessionToken);
  await expectQuestion(player, "How many tones did you hear?");
  expect(textOf(player, "#item-label")).toBe("Questions 1 to 2 of 2");
  player.dispatchEvent(new MediaPlayedEvent("PLAYS" as ResponseId, 1));
  expect(await questionsOf(player)).toEqual(["Questions 1 to 2, not answered"]);
  await press(player, "[data-choice-identifier]");
  expect(await questionsOf(player)).toEqual([
    "Questions 1 to 2, 1 of 2 answered",
  ]);
});

/** player/shell#Back to a question about to be passed over */
test("a question answered after the page that says it is not answered is left at once", async () => {
  interceptRequests(isForItem, async (send) =>
    jsonResponse(await linearView(send)),
  );
  const player = await openPlayer(PLANETS);
  await press(player, '[part="next"]');
  await press(player, '[part="back"]');
  await expect.poll(() => focusedElement()?.getAttribute("part")).toBe("item");
  await answer(player, "ChoiceB");
  await press(player, '[part="next"]');
  await expectQuestion(player, "Which planet is the largest?");
  expect(
    findThroughShadowRoots(player, "provatia-answer-check"),
  ).toBeUndefined();
});

/** player/shell#Answer the kernel refuses */
test("a question whose answer the kernel refused is not passed over as answered", async () => {
  interceptRequests(
    (request) => isForItem(request) || request.url.endsWith("/responses"),
    async (send, request) =>
      isForItem(request)
        ? jsonResponse(await linearView(send))
        : jsonResponse(
            {
              type: "about:blank",
              title: "Unprocessable Content",
              status: 422,
              code: "invalid_request",
              detail: "the response is refused",
            },
            422,
            "application/problem+json",
          ),
  );
  const player = await openPlayer(PLANETS);
  await press(player, '[data-choice-identifier="ChoiceB"]');
  await expect
    .poll(() => noticesOf(player))
    .toContain(STRINGS.notices.unsaved.other({ first: 1, last: 1 }));
  await press(player, '[part="next"]');
  const page = await whenShown(
    player,
    '[part="check"] > provatia-answer-check',
  );
  expect(textOf(page, "h2")).toBe(ENGLISH_LATER.check.lastUnanswered);
});

/** player/shell#Next past a default in a linear part */
test("a question that holds its author's default is asked about, until the candidate chooses the same", async () => {
  interceptRequests(isForItem, async (send) =>
    jsonResponse({
      ...(await linearView(send)),
      responses: { RESPONSE: { base: { identifier: "ChoiceB" } } },
    }),
  );
  const player = await openPlayer(PLANETS);
  await whenShown(player, '[data-choice-identifier="ChoiceB"]');
  expect(textOf(player, '[part="status"]')).toBe("");
  await press(player, '[part="next"]');
  const page = await whenShown(
    player,
    '[part="check"] > provatia-answer-check',
  );
  expect(textOf(page, "h2")).toBe(ENGLISH_LATER.check.lastUnanswered);
  await press(player, '[part="back"]');
  await expect.poll(() => focusedElement()?.getAttribute("part")).toBe("item");
  await answer(player, "ChoiceB");
  await press(player, '[part="next"]');
  await expectQuestion(player, "Which planet is the largest?");
});

/** player/rendering#Content fixed to the screen */
test("what content fixes to the screen, above all else, covers none of the moves", async () => {
  const player = await openPlayer(PLANETS);
  const prompt = await whenShown(player, '[slot="prompt"]');
  const cover = document.createElement("p");
  // As the item's stylesheet may, which its root holds.
  const style = document.createElement("style");
  style.textContent = "p { position: fixed; inset: 0; z-index: 9999; }";
  (prompt.getRootNode() as ShadowRoot).append(style, cover);
  expect(getComputedStyle(cover).position).toBe("fixed");
  const next = await whenShown(player, '[part="next"]');
  const { left, top, width, height } = next.getBoundingClientRect();
  const at = [left + width / 2, top + height / 2] as const;
  expect((next.getRootNode() as ShadowRoot).elementFromPoint(...at)).toBe(next);
  expect(document.elementFromPoint(...at)).toBe(player);
  expect(player.shadowRoot?.elementFromPoint(...at)?.localName).toBe(
    "provatia-navigation",
  );
});

/** player/shell#Question whose constraints ask for an answer */
test("a question whose constraints ask for an answer says at once what it needs, and offers no way on without one", async () => {
  const player = await openPlayer(OPERATIONS_LINEAR);
  await press(player, '[part="next"]');
  await expect
    .poll(() => noticesOf(player))
    .toEqual([STRINGS.notices.noReturn, STRINGS.notices.invalid]);
  expect(
    findThroughShadowRoots(player, '[slot="messages"]')?.textContent.trim(),
  ).toBe("Choose two answers");
  expect(findThroughShadowRoots(player, '[part="go-on"]')).toBeUndefined();
});

/** player/shell#Information without a question */
test.each([
  [
    "that has no interaction",
    {
      markup:
        '<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="read" title="Read" adaptive="false" time-dependent="false"><qti-item-body><p>Read this first.</p></qti-item-body></qti-assessment-item>',
      responses: {},
    },
  ],
  ["that takes no answer any more", { item_state: "closed" }],
])("an item of a linear part %s is left at once", async (_, changed) => {
  interceptRequests(isForItem, async (send) =>
    jsonResponse({ ...(await linearView(send)), ...changed }),
  );
  const player = await openPlayer(PLANETS);
  await press(player, '[part="next"]');
  await expectQuestion(player, "Which planet is the largest?");
});

/** player/shell#Question to be answered before going on */
test.each([["move_not_available"], ["items_unanswered"]])(
  "the way on that the kernel holds back with %s stays offered, and says what to do first",
  async (code) => {
    let isHeld = true;
    interceptRequests(
      (request) =>
        isForItem(request) ||
        (isHeld && request.method === "POST" && request.url.endsWith("/moves")),
      async (send, request) =>
        isForItem(request)
          ? jsonResponse(
              await linearView(send, {
                next: false,
                next_needs_response: true,
              }),
            )
          : jsonResponse(
              {
                type: "about:blank",
                title: "Conflict",
                status: 409,
                code,
                detail: "the item is not answered",
              },
              409,
              "application/problem+json",
            ),
    );
    const player = await openPlayer(PLANETS);
    await press(player, '[part="next"]');
    await expect
      .poll(() => noticesOf(player))
      .toEqual([STRINGS.notices.noReturn, STRINGS.notices.held]);
    await answer(player, "ChoiceB");
    expect(noticesOf(player)).toEqual([STRINGS.notices.noReturn]);
    isHeld = false;
    await press(player, '[part="next"]');
    await expectQuestion(player, "Which planet is the largest?");
  },
);

/** player/shell#End after a page of instructions */
test("a page of no question that ends a linear test is named by its title, and not called unanswered before the end", async () => {
  interceptRequests(isForItem, async (send) =>
    jsonResponse({
      ...(await linearView(send, {
        titles: { I1: "Petunjuk" },
        next_ends_test: true,
      })),
      number: undefined,
    }),
  );
  const player = await openPlayer(PLANETS);
  await whenShown(player, '[part="numbers"]');
  expect(textOf(player, "#item-label")).toBe("Petunjuk");
  const page = await checkAnswers(player);
  expect(textOf(page, "h2")).toBe(ENGLISH_LATER.check.last);
});

/** The kernel's refusal of what a minimum time holds back for `seconds` yet. */
function refusedForMinimumTime(seconds: number): Response {
  return jsonResponse(
    {
      type: "about:blank",
      title: "Conflict",
      status: 409,
      code: "minimum_time_not_elapsed",
      detail: "the move leaves a timed unit before its minimum time",
      seconds_until_allowed: seconds,
    },
    409,
    "application/problem+json",
  );
}

/** player/shell#Next before the minimum time */
test("a move that a minimum time holds back leaves the question on screen, told when the candidate can go on", async () => {
  interceptRequests(
    (request) =>
      isForItem(request) ||
      (request.method === "POST" && request.url.endsWith("/moves")),
    async (send, request) =>
      isForItem(request)
        ? jsonResponse(await linearView(send))
        : refusedForMinimumTime(44.2),
  );
  const player = await openPlayer(PLANETS);
  await answer(player, "ChoiceB");
  await press(player, '[part="next"]');
  await expect
    .poll(() => textOf(player, '[role="status"] [data-notice="minimum-time"]'))
    .toBe(STRINGS.notices.moveAfterMinimumTime("45 seconds"));
  expect(noticesOf(player)).not.toContain(STRINGS.notices.held);
  await expectQuestion(player, "Which planet is known as the red planet?");
});

/** player/shell#Next part before the minimum time */
test("a next part that a minimum time holds back keeps the candidate on the page before the end, told when it can be opened", async () => {
  interceptRequests(
    (request) =>
      isForItem(request) ||
      (request.method === "POST" && request.url.endsWith("/moves")),
    async (send, request) => {
      if (!isForItem(request)) {
        return refusedForMinimumTime(44.2);
      }
      const view = (await (await send()).json()) as { moves: object };
      return jsonResponse({
        ...view,
        moves: { ...view.moves, end_test_part: true, end_test: false },
      });
    },
  );
  const player = await openPlayer(PLANETS);
  const page = await checkAnswers(player);
  expect(findThroughShadowRoots(page, '[part="to-end-test"]')).toBeUndefined();
  await press(player, '[part="end-test-part"]');
  await expect
    .poll(() => textOf(player, '[role="status"] [data-notice="minimum-time"]'))
    .toBe(STRINGS.notices.partAfterMinimumTime("45 seconds"));
  expect(page.checkVisibility()).toBe(true);
});

/** player/shell#End of a test part */
test("a test part that another follows is left only from the page that says its questions cannot be opened again", async () => {
  interceptRequests(isForItem, async (send) => {
    const view = (await (await send()).json()) as { moves: object };
    return jsonResponse({
      ...view,
      moves: { ...view.moves, next: false, end_test_part: true },
    });
  });
  const requests = recordRequests();
  const player = await openPlayer(PLANETS);
  await whenShown(player, "nav");
  expect(findThroughShadowRoots(player, '[part="next"]')).toBeUndefined();
  const page = await checkAnswers(player);
  expect(textOf(page, '[part="check"] > p')).toBe(
    ENGLISH_LATER.check.finalPart,
  );
  await press(player, '[part="end-test-part"]');
  await expect
    .poll(() => requests().filter(({ url }) => url.endsWith("/moves")).length)
    .toBe(1);
});

/** Leaves every request of the page unanswered until the returned is called. */
function goOffline(): () => void {
  let isOffline = true;
  interceptRequests(
    () => isOffline,
    () => Promise.reject(new TypeError("Failed to fetch")),
  );
  return () => {
    isOffline = false;
    window.dispatchEvent(new Event("online"));
  };
}

/** player/shell#Next while offline */
test("the next question asked for without a connection opens by itself once it is back, with the answer given meanwhile saved", async () => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  const player = placePlayer(candidateSessionToken);
  await whenShown(player, '[data-choice-identifier="ChoiceB"]');
  const goOnline = goOffline();
  await press(player, '[part="next"]');
  await expect
    .poll(() => noticesOf(player))
    .toEqual([STRINGS.notices.offlineMove]);
  await press(player, '[data-choice-identifier="ChoiceB"]');
  await expect
    .poll(() => textOf(player, '[part="status"]'))
    .toBe(STRINGS.save.kept);
  goOnline();
  await expectQuestion(player, "Which planet is the largest?");
  const client = await candidateClient(candidateSessionToken);
  expect((await client.item()).moves.answered).toEqual(["I1"]);
});

/** player/shell#End before the minimum time */
test("an end that a minimum time holds back keeps the candidate on the page before the end, told when the test can be ended", async () => {
  interceptRequests(
    ({ method, url }) => method === "POST" && url.endsWith("/end"),
    () => Promise.resolve(refusedForMinimumTime(1_200)),
  );
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  const player = placePlayer(candidateSessionToken);
  const page = await checkAnswers(player);
  (await whenShown(page, '[part="end-test"]')).click();
  await expect
    .poll(() => textOf(player, '[role="status"] [data-notice="minimum-time"]'))
    .toBe(STRINGS.notices.endAfterMinimumTime("20 minutes"));
  expect(page.checkVisibility()).toBe(true);
  expect(findThroughShadowRoots(page, '[part="end-test"]')).toBeDefined();
  const client = await candidateClient(candidateSessionToken);
  expect((await client.state()).state).toBe("in_progress");
});

/** player/shell#End while offline */
test("the end asked for without a connection comes once it is back, and the candidate is told to leave the page open", async () => {
  const player = await openPlayer(PLANETS);
  const page = await checkAnswers(player);
  const goOnline = goOffline();
  (await whenShown(page, '[part="end-test"]')).click();
  await expect
    .poll(() => noticesOf(player))
    .toEqual([STRINGS.notices.offlineEnd]);
  goOnline();
  await expect
    .poll(() => textOf(player, ".over"))
    .toBe(`${STRINGS.player.over.ended} ${STRINGS.player.allSaved}`);
  // Said after the heading has taken the focus.
  expect(textOf(player, '.over [role="status"]')).toBe(STRINGS.player.allSaved);
});
