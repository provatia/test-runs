import {
  findThroughShadowRoots,
  focusedElement,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import {
  PLANETS,
  SAMPLE,
  TIMING,
} from "@provatia/kernel-testing/test-packages";
import {
  LIMIT_TEST_MILLISECONDS,
  LIMIT_WAIT_MILLISECONDS,
} from "@provatia/kernel-testing/waits";
import { ENGLISH } from "@provatia/player-components/locales";
import { expect, onTestFinished, test, vi } from "vitest";
import { commands } from "vitest/browser";

import "../../src/index.ts";
import {
  interceptRequests,
  noticesOf,
  openPlayer,
  placePlayer,
  recordRequests,
  textOf,
} from "./placed-player.ts";

/**
 * player/shell#Elapsed section time
 * player/shell#Linear part
 * player/shell#First question of a linear part
 */
test(
  "when a section's time ends, the player shows the item the kernel moved the candidate to and tells that the section's time ended",
  { timeout: LIMIT_TEST_MILLISECONDS },
  async () => {
    const { candidateSessionToken } = await startAttemptOf(TIMING);
    const element = placePlayer(candidateSessionToken);
    await expect
      .poll(() => textOf(element, '[slot="prompt"]'))
      .toBe("Which planet is nearest the Sun?");
    const { noReturn } = ENGLISH.strings.notices;
    expect(noticesOf(element)).toContain(noReturn);
    (await whenShown(element, "input[data-choice-identifier]")).focus();
    await expect
      .poll(() => textOf(element, '[slot="prompt"]'), {
        timeout: LIMIT_WAIT_MILLISECONDS,
      })
      .toBe("Which planet has the hottest surface?");
    expect(noticesOf(element)).toContain(
      ENGLISH.strings.notices.ended("Warm-up"),
    );
    expect(noticesOf(element)).not.toContain(noReturn);
    // The focus was on what is gone.
    await expect
      .poll(() => focusedElement()?.getAttribute("part"))
      .toBe("item");
    // Only the test has a time limit now, so its time stands alone.
    expect(textOf(element, '[part="time"]')).toMatch(/^0[45]:\d\d$/);
    // The test part is navigated in linear mode, so the kernel reports no
    // move back.
    expect(findThroughShadowRoots(element, '[part="next"]')).toBeDefined();
    expect(
      findThroughShadowRoots(element, '[part="previous"]'),
    ).toBeUndefined();

    element.remove();
    const again = placePlayer(candidateSessionToken);
    await expect.poll(() => noticesOf(again)).toContain(noReturn);
  },
);

/** player/shell#Time of a question ends */
test(
  "when the time of the question on screen ends in a linear part, the player shows the next and tells once that the time of the question ended",
  { timeout: LIMIT_TEST_MILLISECONDS },
  async () => {
    const { candidateSessionToken } = await commands.startTimedQuestion(
      "max-time",
      3,
    );
    const element = placePlayer(candidateSessionToken);
    await expect
      .poll(() => textOf(element, '[slot="prompt"]'))
      .toBe("Which planet is known as the red planet?");
    (await whenShown(element, "input[data-choice-identifier]")).focus();
    await expect
      .poll(() => textOf(element, '[slot="prompt"]'), {
        timeout: LIMIT_WAIT_MILLISECONDS,
      })
      .toBe("Which planet is the largest?");
    const ended = ENGLISH.strings.notices.ended("question 1");
    expect(noticesOf(element).filter((notice) => notice === ended)).toEqual([
      ended,
    ]);
    await expect
      .poll(() => focusedElement()?.getAttribute("part"))
      .toBe("item");
  },
);

/** player/accessibility#Question that the time brings to the region with the focus */
test(
  "the next question takes the focus anew where the region had it as the time of the question before ended",
  { timeout: LIMIT_TEST_MILLISECONDS },
  async () => {
    const { candidateSessionToken } = await commands.startTimedQuestion(
      "max-time",
      3,
    );
    const element = placePlayer(candidateSessionToken);
    const prompt = () => textOf(element, '[slot="prompt"]');
    await expect.poll(prompt).toBe("Which planet is known as the red planet?");
    const region = await whenShown(element, '[part="item"]');
    void element.focusQuestion();
    await expect.poll(focusedElement).toBe(region);
    const askedAtFocus: string[] = [];
    region.addEventListener("focus", () => {
      askedAtFocus.push(prompt() ?? "");
    });
    await expect
      .poll(prompt, { timeout: LIMIT_WAIT_MILLISECONDS })
      .toBe("Which planet is the largest?");
    await expect
      .poll(() => askedAtFocus)
      .toEqual(["Which planet is the largest?"]);
    expect(focusedElement()).toBe(region);
  },
);

/** player/shell#Move allowed once the minimum time has passed */
test(
  "a candidate held at a question for its minimum time is told when they can go on, and once they can, and the next question then opens",
  { timeout: LIMIT_TEST_MILLISECONDS },
  async () => {
    const { candidateSessionToken } = await commands.startTimedQuestion(
      "min-time",
      10,
    );
    const element = placePlayer(candidateSessionToken);
    const next = await whenShown(element, '[part="next"]');
    (await whenShown(element, "input[data-choice-identifier]")).click();
    next.click();
    const notice = () => textOf(element, '[data-notice="minimum-time"]');
    await expect
      .poll(notice)
      .toMatch(/^You can go on in \d+ seconds?, not before\.$/);
    await expect
      .poll(notice, { timeout: LIMIT_WAIT_MILLISECONDS })
      .toBe(ENGLISH.strings.notices.moveAllowed);
    next.click();
    await expect
      .poll(() => textOf(element, '[slot="prompt"]'))
      .toBe("Which planet is the largest?");
    expect(notice()).toBeUndefined();
  },
);

/** player/shell#Press as the question changes */
test(
  "a press as the time of a question ends chooses nothing of the question that took its place, and one a second later does",
  { timeout: LIMIT_TEST_MILLISECONDS },
  async () => {
    const { candidateSessionToken } = await commands.startTimedQuestion(
      "max-time",
      3,
    );
    const element = placePlayer(candidateSessionToken);
    await whenShown(element, "input[data-choice-identifier]");
    await expect
      .poll(() => textOf(element, '[slot="prompt"]'), {
        timeout: LIMIT_WAIT_MILLISECONDS,
        interval: 20,
      })
      .toBe("Which planet is the largest?");
    const option = (await whenShown(
      element,
      "input[data-choice-identifier]",
    )) as HTMLInputElement;
    option.click();
    expect(option.checked).toBe(false);
    await expect
      .poll(() => {
        option.click();
        return option.checked;
      })
      .toBe(true);
  },
);

/** player/shell#Press as a move is answered late */
test("a press as the next question comes a second after Next chooses nothing there, and a later one does", async () => {
  interceptRequests(
    ({ url }) => url.endsWith("/moves"),
    async (send) => {
      await new Promise((resolve) => setTimeout(resolve, 1000));
      return send();
    },
  );
  const element = await openPlayer(PLANETS);
  (await whenShown(element, '[part="next"]')).click();
  await expect
    .poll(() => textOf(element, '[slot="prompt"]'), { interval: 20 })
    .toBe("Which planet is the largest?");
  const option = (await whenShown(
    element,
    "input[data-choice-identifier]",
  )) as HTMLInputElement;
  option.click();
  expect(option.checked).toBe(false);
  await expect
    .poll(() => {
      option.click();
      return option.checked;
    })
    .toBe(true);
});

/** player/shell#Next pressed again as a move is answered late */
test("a press on Next as the next question comes a second after the one before stays at that question, and a later one goes on", async () => {
  interceptRequests(
    ({ url }) => url.endsWith("/moves"),
    async (send) => {
      await new Promise((resolve) => setTimeout(resolve, 1000));
      return send();
    },
  );
  const element = await openPlayer(PLANETS);
  const pressNext = async () =>
    (await whenShown(element, '[part="next"]')).click();
  const prompt = () => textOf(element, '[slot="prompt"]');
  await pressNext();
  await expect
    .poll(prompt, { interval: 20 })
    .toBe("Which planet is the largest?");
  await pressNext();
  await new Promise((resolve) => setTimeout(resolve, 1500));
  expect(prompt()).toBe("Which planet is the largest?");
  await pressNext();
  await expect.poll(prompt).not.toBe("Which planet is the largest?");
});

/** player/shell#Next pressed again as the last question comes */
test("a press on Review as the last question comes a second after Next leaves that question on screen, and a later one opens the review", async () => {
  const element = await openPlayer(PLANETS);
  const prompt = () => textOf(element, '[slot="prompt"]');
  const press = async (part: string) =>
    (await whenShown(element, `button[part="${part}"]`)).click();
  await press("next");
  await expect.poll(prompt).toBe("Which planet is the largest?");
  interceptRequests(
    ({ url }) => url.endsWith("/moves"),
    async (send) => {
      await new Promise((resolve) => setTimeout(resolve, 1000));
      return send();
    },
  );
  await press("next");
  await expect
    .poll(prompt, { interval: 20 })
    .toBe("Which planet is called the morning star?");
  const review = () => findThroughShadowRoots(element, "provatia-answer-check");
  await press("check");
  await new Promise((resolve) => setTimeout(resolve, 600));
  expect(review()).toBeUndefined();
  await press("check");
  await expect.poll(review).toBeDefined();
});

/** player/shell#Next asked for as the time of a question ends */
test(
  "Next pressed at a question whose time ends before its answer is read passes over no other question",
  { timeout: LIMIT_TEST_MILLISECONDS },
  async () => {
    const { candidateSessionToken } = await commands.startTimedQuestion(
      "max-time",
      3,
    );
    const requests = recordRequests();
    const element = placePlayer(candidateSessionToken);
    await whenShown(element, "input[data-choice-identifier]");
    const item = element.shadowRoot?.querySelector("provatia-item");
    const navigation = element.shadowRoot?.querySelector("provatia-navigation");
    if (!item || !navigation) {
      throw new Error("the player shows no item");
    }
    const prompt = () => textOf(element, '[slot="prompt"]');
    // An interaction that takes as long to report as is left of the time, as
    // a portable custom interaction may.
    const reported = Promise.withResolvers<undefined>();
    vi.spyOn(item, "readResponses").mockReturnValue(reported.promise);
    (await whenShown(element, '[part="next"]')).click();
    await expect
      .poll(prompt, { timeout: LIMIT_WAIT_MILLISECONDS })
      .toBe("Which planet is the largest?");
    reported.resolve(undefined);
    await expect.poll(() => navigation.busy).toBe(false);
    expect(prompt()).toBe("Which planet is the largest?");
    expect(
      findThroughShadowRoots(element, '[part="check"]')?.checkVisibility(),
    ).toBe(false);
    expect(requests().filter(({ url }) => url.endsWith("/moves"))).toEqual([]);
  },
);

/** player/shell#Delivery's end reached */
test(
  "when the delivery's end completes the attempt, the player says so and shows no item",
  { timeout: LIMIT_TEST_MILLISECONDS },
  async () => {
    const { candidateSessionToken } = await startAttemptOf(SAMPLE, {
      endsInSeconds: 2,
    });
    const element = placePlayer(candidateSessionToken);
    await expect
      .poll(() => textOf(element, ".over h2"), {
        timeout: LIMIT_WAIT_MILLISECONDS,
      })
      .toBe(ENGLISH.strings.player.over.delivery_ended);
    expect(findThroughShadowRoots(element, '[slot="prompt"]')).toBeUndefined();
  },
);

/**
 * player/shell#End asked for with questions open
 * player/shell#End that waits in a test with a time limit
 */
test.each([
  [
    "no time limit",
    {},
    "If you do not know an answer, give the one you think best.",
  ],
  [
    "a delivery that ends",
    { endsInSeconds: 600 },
    "The test also ends by itself when the time is up.",
  ],
] as const)(
  "where the end waits for every answer, and with %s, the page before the end says when else the test ends, and advises to guess only where it does not",
  async (_, options, said) => {
    const { candidateSessionToken } = await startAttemptOf(SAMPLE, {
      ...options,
      end_waits_for_answers: true,
    });
    const element = placePlayer(candidateSessionToken);
    (await whenShown(element, '[part="place"]')).click();
    (await whenShown(element, 'button[part="check"]')).click();
    await expect
      .poll(() => textOf(element, '[part="check"] p'))
      .toBe(`You can end once every question is answered. ${said}`);
  },
);

test("10 ticks of a timer parse nothing of the item on screen", async () => {
  const { candidateSessionToken } = await startAttemptOf(SAMPLE, {
    endsInSeconds: 600,
  });
  // The player counts by the page's timers and its monotonic clock.
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  const element = placePlayer(candidateSessionToken);
  await whenShown(element, "provatia-choice-interaction");
  const shown = () => textOf(element, '[part="time"]') ?? "";
  const seconds = (time: string) => {
    const [minutes = 0, rest = 0] = time.split(":").map(Number);
    return minutes * 60 + rest;
  };
  const before = seconds(shown());
  const parsing = vi.spyOn(DOMParser.prototype, "parseFromString");
  onTestFinished(() => parsing.mockRestore());
  await vi.advanceTimersByTimeAsync(10_000);
  expect(before - seconds(shown())).toBe(10);
  expect(parsing).not.toHaveBeenCalled();
});
