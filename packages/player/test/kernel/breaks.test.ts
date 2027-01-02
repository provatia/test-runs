import {
  findThroughShadowRoots,
  focusedElement,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import type { ResponseId, SaveId } from "@provatia/kernel-client";
import {
  giveBreakBack,
  resumeAttempt,
  suspendAttempt,
} from "@provatia/kernel-testing/management";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import {
  LIMIT_TEST_MILLISECONDS,
  LIMIT_WAIT_MILLISECONDS,
} from "@provatia/kernel-testing/waits";
import { ENGLISH } from "@provatia/player-components/locales";
import { expect, test } from "vitest";
import { commands, userEvent } from "vitest/browser";

import "../../src/index.ts";
import {
  candidateClient,
  held,
  interceptRequests,
  isForItem,
  moveTo,
  noticesOf,
  openPlayer,
  placePlayer,
  recordASecond,
  recordRequests,
  textOf,
} from "./placed-player.ts";

/** What the candidate types. */
const ANSWER = "Twenty-two kilometres";

const ON_BREAK = "You are on a break. Your time stands still.";

const OVER = "Your break is over. The time of the test is running.";

/** Presses the control of `element` that takes a break, once it is shown. */
async function takeBreak(element: HTMLElement): Promise<void> {
  (await whenShown(element, '[part="break"]')).click();
}

/** What `selector` finds in the break's screen in `element` says. */
function onScreen(element: HTMLElement, selector: string): string | undefined {
  const screen = findThroughShadowRoots(element, "provatia-break");
  return screen === undefined ? undefined : textOf(screen, selector);
}

/** What the heading of the break's screen in `element` says. */
function headingOf(element: HTMLElement): string | undefined {
  return onScreen(element, "h2");
}

/** Whether `element` shows a control that returns from a break. */
function offersReturn(element: HTMLElement): boolean {
  return findThroughShadowRoots(element, '[part="return"]') !== undefined;
}

/**
 * player/shell#Break by keyboard and screen reader
 * player/shell#Question during a break
 *
 * `../screen-reader/break.spec.ts` hears the first; here the heading that
 * has the focus says it.
 */
test("a break taken by the keyboard hides the question, its title, and the answer, offers no tool, and gives them back with the focus on the question", async () => {
  const { candidateSessionToken } = await commands.startAttemptWithBreaks(600);
  const element = placePlayer(candidateSessionToken);
  const field = (await whenShown(element, "textarea")) as HTMLTextAreaElement;
  field.focus();
  await userEvent.keyboard(ANSWER);
  expect(held(element)).toContain(ANSWER);
  expect(held(element)).toContain("How high is this volcano of Mars?");

  (await whenShown(element, '[part="break"]')).focus();
  await userEvent.keyboard("{Enter}");
  await expect.poll(() => headingOf(element)).toBe(ON_BREAK);
  await expect.poll(() => focusedElement()?.localName).toBe("h2");
  for (const hidden of [ANSWER, "volcano", "Olympus Mons", "OLYMPUS"]) {
    expect(held(element)).not.toContain(hidden);
  }
  for (const region of ["toolbar", "navigation"]) {
    expect(
      element.shadowRoot
        ?.querySelector(`[part="${region}"]`)
        ?.checkVisibility(),
    ).toBe(false);
  }
  expect(onScreen(element, ".left")).toMatch(
    /^(10:00|09:5\d) of break time left$/,
  );
  expect(noticesOf(element)).toEqual([]);

  await userEvent.tab();
  await userEvent.keyboard("{Enter}");
  const back = (await whenShown(element, "textarea")) as HTMLTextAreaElement;
  expect(back.value).toBe(ANSWER);
  await expect.poll(() => focusedElement()?.getAttribute("part")).toBe("item");
  expect(headingOf(element)).toBeUndefined();
});

/** player/shell#Candidate without breaks */
test("a candidate who is granted no breaks meets no control and no text of one", async () => {
  const element = await openPlayer(PLANETS);
  await whenShown(element, '[part="next"]');
  await whenShown(element, "provatia-item");
  expect(held(element)).not.toMatch(/break/i);
});

/**
 * player/shell#Attempt suspended by the invigilator during a break
 * player/shell#Break that a pause ended
 */
test("a client that suspends an attempt on a break takes it over: the player shows it suspended, offers no return, and says that the break is over once it resumes, the question hidden until the candidate asks for it", async () => {
  const { attempt, candidateSessionToken } =
    await commands.startAttemptWithBreaks();
  const element = placePlayer(candidateSessionToken);
  await takeBreak(element);
  await expect.poll(() => headingOf(element)).toBe(ON_BREAK);
  await suspendAttempt(attempt);
  await expect
    .poll(() => noticesOf(element))
    .toEqual([ENGLISH.strings.notices.suspended]);
  expect(offersReturn(element)).toBe(false);
  expect(headingOf(element)).toBeUndefined();
  expect(held(element)).not.toContain("volcano");
  await resumeAttempt(attempt);
  await expect.poll(() => headingOf(element)).toBe(OVER);
  await expect.poll(() => focusedElement()?.localName).toBe("h2");
  // It would stand for 6 seconds.
  expect(noticesOf(element)).toEqual([]);
  expect(held(element)).not.toContain("volcano");
  (await whenShown(element, '[part="return"]')).click();
  await whenShown(element, "textarea");
  expect(offersReturn(element)).toBe(false);
  expect(noticesOf(element)).toEqual([]);
});

/** player/shell#Break given back after a pause */
test("a break given back after a pause stands there again, from which the candidate returns, and no notice says that they can go on", async () => {
  const { attempt, candidateSessionToken } =
    await commands.startAttemptWithBreaks(600);
  const element = placePlayer(candidateSessionToken);
  await takeBreak(element);
  await expect.poll(() => headingOf(element)).toBe(ON_BREAK);
  await suspendAttempt(attempt);
  await expect
    .poll(() => noticesOf(element))
    .toEqual([ENGLISH.strings.notices.suspended]);
  await giveBreakBack(attempt);
  await expect.poll(() => headingOf(element)).toBe(ON_BREAK);
  await expect.poll(() => focusedElement()?.localName).toBe("h2");
  expect(onScreen(element, ".left")).toMatch(
    /^(10:00|09:[45]\d) of break time left$/,
  );
  // Each notice would stand for 6 seconds.
  expect(noticesOf(element)).toEqual([]);
  (await whenShown(element, '[part="return"]')).click();
  await whenShown(element, "textarea");
  expect(noticesOf(element)).toEqual([]);
});

/** player/shell#Limit reached with the candidate away */
test(
  "at the limit the player says that the break is over and the time runs, and shows the question once the candidate asks for it",
  { timeout: LIMIT_TEST_MILLISECONDS },
  async () => {
    const { attempt, candidateSessionToken } =
      await commands.startAttemptWithBreaks(4);
    let questions = 0;
    interceptRequests(isForItem, async (send) => {
      const answer = await send();
      const question = await answer.text();
      questions += 1;
      return new Response(question, answer);
    });
    const element = placePlayer(candidateSessionToken);
    await takeBreak(element);
    await expect
      .poll(() => textOf(element, '[data-notice="last-minute"]'))
      .toContain("The last minute of your break time has begun.");
    await expect
      .poll(() => headingOf(element), { timeout: LIMIT_WAIT_MILLISECONDS })
      .toBe(OVER);
    await expect
      .poll(() => onScreen(element, ".left") ?? "", {
        timeout: LIMIT_WAIT_MILLISECONDS,
      })
      .toMatch(/^(20:00|19:\d\d) left in the test$/);
    const client = await candidateClient(candidateSessionToken);
    expect((await client.state()).state).toBe("in_progress");
    // The question has come again, and waits for the candidate.
    await expect.poll(() => questions).toBe(2);
    await new Promise(requestAnimationFrame);
    expect(held(element)).not.toContain("volcano");

    // So it does through a pause that comes meanwhile.
    await suspendAttempt(attempt);
    await expect
      .poll(() => noticesOf(element))
      .toEqual([ENGLISH.strings.notices.suspended]);
    expect(held(element)).not.toContain("volcano");
    expect(offersReturn(element)).toBe(false);
    await resumeAttempt(attempt);
    await expect.poll(() => headingOf(element)).toBe(OVER);
    expect(noticesOf(element)).toEqual([]);
    expect(held(element)).not.toContain("volcano");
    (await whenShown(element, '[part="return"]')).click();
    await whenShown(element, "textarea");
    await expect
      .poll(() => focusedElement()?.getAttribute("part"))
      .toBe("item");
    // No time of breaks is left.
    await expect
      .poll(() => textOf(element, '[part="break"]'))
      .toBe("Break time used up");
  },
);

test("a break that a client ends leaves the question hidden until the candidate asks for it", async () => {
  const { attempt, candidateSessionToken } =
    await commands.startAttemptWithBreaks();
  const element = placePlayer(candidateSessionToken);
  await takeBreak(element);
  await expect.poll(() => headingOf(element)).toBe(ON_BREAK);
  await resumeAttempt(attempt);
  await expect.poll(() => headingOf(element)).toBe(OVER);
  expect(held(element)).not.toContain("volcano");
  (await whenShown(element, '[part="return"]')).click();
  await whenShown(element, "textarea");
});

test("a break asked for without a connection is told as not started and the time as running, with the question still there, and can be cancelled", async () => {
  const { candidateSessionToken } = await commands.startAttemptWithBreaks();
  const element = placePlayer(candidateSessionToken);
  await whenShown(element, '[part="break"]');
  let isOnline = false;
  let breaks = 0;
  interceptRequests(
    () => true,
    (send, { url }) => {
      if (!isOnline) {
        return Promise.reject(new TypeError("Failed to fetch"));
      }
      breaks += url.endsWith("/break") ? 1 : 0;
      return send();
    },
  );
  await takeBreak(element);
  const told = () => textOf(element, '[data-notice="waiting"]');
  await expect
    .poll(told)
    .toBe("Your break has not started yet. Until it does, the time runs.");
  await expect
    .poll(() => noticesOf(element))
    .toEqual([
      "Your break has not started yet. Until it does, the time runs.",
      ENGLISH.strings.notices.offline,
    ]);
  await whenShown(element, "textarea");
  const control = () => textOf(element, '[part="break"]');
  await expect.poll(control).toBe("Cancel the break");
  await takeBreak(element);
  await expect.poll(control).toBe("Take a break");
  isOnline = true;
  window.dispatchEvent(new Event("online"));
  await expect
    .poll(() => noticesOf(element))
    .not.toContain(ENGLISH.strings.notices.offline);
  expect(told()).toBeUndefined();
  const client = await candidateClient(candidateSessionToken);
  expect((await client.state()).state).toBe("in_progress");
  expect(breaks).toBe(0);
});

/** player/shell#Break asked for that a pause came before */
test("a break asked for that a pause comes before does not start, which the control says, with the question still there", async () => {
  const { attempt, candidateSessionToken } =
    await commands.startAttemptWithBreaks();
  const element = placePlayer(candidateSessionToken);
  await whenShown(element, '[part="break"]');
  interceptRequests(
    ({ url }) => url.endsWith("/break"),
    () => Promise.reject(new TypeError("Failed to fetch")),
  );
  await takeBreak(element);
  await expect
    .poll(() => textOf(element, '[part="break"]'))
    .toBe("Cancel the break");
  await suspendAttempt(attempt);
  const told = () => textOf(element, '[data-notice="overtaken"]');
  await expect.poll(told).toContain("Your break did not start");
  await resumeAttempt(attempt);
  await expect
    .poll(() => noticesOf(element))
    .toContain(ENGLISH.strings.notices.resumed);
  expect(told()).toContain("Your break did not start");
  await whenShown(element, "textarea");
  expect(textOf(element, '[part="break"]')).toBe("Take a break");
  const client = await candidateClient(candidateSessionToken);
  expect((await client.state()).state).toBe("in_progress");
});

/** player/shell#Return asked for without a connection */
test("a return asked for without a connection says that the time may be running, and opens the question by itself once it is back", async () => {
  const { candidateSessionToken } = await commands.startAttemptWithBreaks();
  const element = placePlayer(candidateSessionToken);
  await takeBreak(element);
  await expect.poll(() => headingOf(element)).toBe(ON_BREAK);
  let isOnline = false;
  interceptRequests(
    () => true,
    async (send, { url }) => {
      if (!isOnline) {
        if (url.endsWith("/return")) {
          // The kernel has the return, and its answer is lost.
          await send();
        }
        throw new TypeError("Failed to fetch");
      }
      return send();
    },
  );
  (await whenShown(element, '[part="return"]')).click();
  await expect
    .poll(() => headingOf(element))
    .toBe("You have asked to go on with the test.");
  expect(textOf(element, '[data-notice="offline"]')).toContain(
    "The time of the test may already be running.",
  );
  isOnline = true;
  window.dispatchEvent(new Event("online"));
  await whenShown(element, "textarea");
  await expect.poll(() => focusedElement()?.getAttribute("part")).toBe("item");
});

test("what the candidate types as another page starts the break is there on return", async () => {
  const { candidateSessionToken } = await commands.startAttemptWithBreaks();
  const typed = Promise.withResolvers<undefined>();
  let isTold = false;
  interceptRequests(
    ({ url }) => url.includes("wait="),
    async (send) => {
      const answer = await send();
      isTold = true;
      await typed.promise;
      return answer;
    },
  );
  const element = placePlayer(candidateSessionToken);
  const field = (await whenShown(element, "textarea")) as HTMLTextAreaElement;
  const client = await candidateClient(candidateSessionToken);
  field.focus();
  await client.takeBreak({ save: crypto.randomUUID() as SaveId });
  await expect.poll(() => isTold).toBe(true);
  await userEvent.keyboard("ab");
  typed.resolve(undefined);
  await expect.poll(() => headingOf(element)).toBe(ON_BREAK);
  (await whenShown(element, '[part="return"]')).click();
  const back = (await whenShown(element, "textarea")) as HTMLTextAreaElement;
  await expect.poll(() => back.value).toBe("ab");
  await expect
    .poll(async () => (await client.item()).responses["RESPONSE" as ResponseId])
    .toEqual({ base: { string: "ab" } });
});

/** player/rendering#Recording played once */
test("a recording played once goes on from where a break stopped it, and counts one play", async () => {
  const { candidateSessionToken } = await commands.startAttemptWithBreaks();
  await moveTo(candidateSessionToken, "ONCE");
  const element = placePlayer(candidateSessionToken);
  const media = (await whenShown(element, "audio")) as HTMLAudioElement;
  await userEvent.click(await whenShown(element, "[data-play]"));
  await expect.poll(() => media.currentTime).toBeGreaterThan(1);
  await takeBreak(element);
  await expect.poll(() => headingOf(element)).toBe(ON_BREAK);
  await expect.poll(() => media.paused).toBe(true);
  const reached = media.currentTime;

  (await whenShown(element, '[part="return"]')).click();
  const back = (await whenShown(element, "audio")) as HTMLAudioElement;
  await expect.poll(() => back.currentTime).toBeCloseTo(reached, 1);
  await userEvent.click(await whenShown(element, "[data-play]"));
  await expect.poll(() => back.currentTime).toBeGreaterThan(reached + 0.2);
  const client = await candidateClient(candidateSessionToken);
  expect((await client.item()).responses).toMatchObject({
    PLAYS: { base: { integer: 1 } },
  });
});

/** player/rendering#Pause during the break of a recording played once */
test.each([
  { back: "gives the break back", goOn: giveBreakBack, heading: ON_BREAK },
  { back: "ends the break", goOn: resumeAttempt, heading: OVER },
])(
  "a recording played once goes on from where a break stopped it, and counts one play, where a pause comes into the break and $back",
  async ({ goOn, heading }) => {
    const { attempt, candidateSessionToken } =
      await commands.startAttemptWithBreaks(600);
    await moveTo(candidateSessionToken, "ONCE");
    const element = placePlayer(candidateSessionToken);
    const media = (await whenShown(element, "audio")) as HTMLAudioElement;
    await userEvent.click(await whenShown(element, "[data-play]"));
    await expect.poll(() => media.currentTime).toBeGreaterThan(1);
    await takeBreak(element);
    await expect.poll(() => headingOf(element)).toBe(ON_BREAK);
    await expect.poll(() => media.paused).toBe(true);
    const reached = media.currentTime;

    await suspendAttempt(attempt);
    await expect
      .poll(() => noticesOf(element))
      .toEqual([ENGLISH.strings.notices.suspended]);
    await goOn(attempt);
    await expect.poll(() => headingOf(element)).toBe(heading);
    (await whenShown(element, '[part="return"]')).click();
    const back = (await whenShown(element, "audio")) as HTMLAudioElement;
    await expect.poll(() => back.currentTime).toBeCloseTo(reached, 1);
    await userEvent.click(await whenShown(element, "[data-play]"));
    await expect.poll(() => back.currentTime).toBeGreaterThan(reached + 0.2);
    const client = await candidateClient(candidateSessionToken);
    expect((await client.item()).responses).toMatchObject({
      PLAYS: { base: { integer: 1 } },
    });
  },
);

/** player/rendering#Pause during the break of a recording that starts by itself */
test.each([
  { reader: "no screen reader", hasScreenReader: false },
  { reader: "a screen reader", hasScreenReader: true },
])(
  "with $reader, a recording that starts by itself is silent from a break, through a pause that ends it, until the candidate asks for the question, and goes on from its place",
  async ({ hasScreenReader }) => {
    const { attempt, candidateSessionToken } =
      await commands.startSoundedQuestion(hasScreenReader);
    // A browser starts no sound in a page that nobody has pressed in.
    await userEvent.click(document.body);
    const element = placePlayer(candidateSessionToken);
    const media = (await whenShown(element, "audio")) as HTMLAudioElement;
    if (hasScreenReader) {
      await userEvent.click(await whenShown(element, '[part="start"]'));
    }
    await expect.poll(() => media.currentTime).toBeGreaterThan(1);
    await takeBreak(element);
    await expect.poll(() => headingOf(element)).toBe(ON_BREAK);
    await expect.poll(() => media.paused).toBe(true);
    const reached = media.currentTime;
    const played: string[] = [];
    media.addEventListener("play", () => played.push("play"));

    await suspendAttempt(attempt);
    await expect
      .poll(() => noticesOf(element))
      .toEqual([ENGLISH.strings.notices.suspended]);
    await resumeAttempt(attempt);
    await expect.poll(() => headingOf(element)).toBe(OVER);
    expect(played).toEqual([]);
    (await whenShown(element, '[part="return"]')).click();
    const back = (await whenShown(element, "audio")) as HTMLAudioElement;
    if (hasScreenReader) {
      const play = await whenShown(element, '[part="start"]');
      expect(back.paused).toBe(true);
      expect(back.currentTime).toBeCloseTo(reached, 1);
      await userEvent.click(play);
    }
    await expect.poll(() => back.currentTime).toBeGreaterThan(reached + 0.2);
    expect(back.currentTime).toBeLessThan(reached + 5);
  },
);

/** player/rendering#Page loaded anew during a break */
test.each([
  ["during a break", true],
  ["without a break", false],
])(
  "a page loaded anew %s has counted the play of a recording it stopped, and no more",
  async (_, isOnBreak) => {
    const { candidateSessionToken } = await commands.startAttemptWithBreaks();
    await moveTo(candidateSessionToken, "ONCE");
    const left = placePlayer(candidateSessionToken);
    const media = (await whenShown(left, "audio")) as HTMLAudioElement;
    await userEvent.click(await whenShown(left, "[data-play]"));
    await expect.poll(() => media.currentTime).toBeGreaterThan(0);
    const client = await candidateClient(candidateSessionToken);
    const recorded = async () => (await client.item()).responses;
    await expect
      .poll(recorded)
      .toMatchObject({ PLAYS: { base: { integer: 1 } } });
    if (isOnBreak) {
      await takeBreak(left);
      await expect.poll(() => headingOf(left)).toBe(ON_BREAK);
    }
    left.remove();

    const element = placePlayer(candidateSessionToken);
    if (isOnBreak) {
      (await whenShown(element, '[part="return"]')).click();
    }
    const again = (await whenShown(element, "audio")) as HTMLAudioElement;
    const play = await whenShown(element, "[data-play]");
    expect([again.currentTime, play.getAttribute("aria-disabled")]).toEqual([
      0,
      "true",
    ]);
    expect(await recorded()).toMatchObject({ PLAYS: { base: { integer: 1 } } });
  },
);

/**
 * player/rendering#Break confirmed
 * player/rendering#Break not confirmed
 */
test("a break during a recording is confirmed first, the recording going on meanwhile, and starts once the recording is saved", async () => {
  const { candidateSessionToken } = await commands.startAttemptWithBreaks();
  await moveTo(candidateSessionToken, "SPOKEN");
  const element = placePlayer(candidateSessionToken);
  const said = () => textOf(element, "[data-phase]");
  await recordASecond(element);
  const requests = recordRequests();
  const sent = () =>
    requests()
      .filter(({ method }) => method === "POST")
      .map(({ url }) => url.split("/").at(-1));
  const dialog = () =>
    findThroughShadowRoots(element, "dialog:has([part=keep-recording])") as
      HTMLDialogElement | undefined;

  await takeBreak(element);
  await expect.poll(() => dialog()?.open).toBe(true);
  expect(said()).toMatch(/^Recording\. Speak now/);
  (await whenShown(element, '[part="keep-recording"]')).click();
  await expect.poll(() => dialog()?.open).toBe(false);
  expect(said()).toMatch(/^Recording\. Speak now/);
  expect(sent()).not.toContain("break");

  await takeBreak(element);
  await expect.poll(() => dialog()?.open).toBe(true);
  (await whenShown(element, '[part="end-recording"]')).click();
  await expect.poll(() => headingOf(element)).toBe(ON_BREAK);
  expect(sent().slice(-2)).toEqual([
    expect.stringMatching(/^files\?/),
    "break",
  ]);

  (await whenShown(element, '[part="return"]')).click();
  await expect.poll(said).toBe("Your answer is recorded.");
  const { responses } = await (
    await candidateClient(candidateSessionToken)
  ).item();
  expect(responses).toMatchObject({
    RESPONSE: {
      base: {
        file: { name: expect.stringMatching(/^recording\./) as unknown },
      },
    },
  });
});

test("a recording under way as another page starts the break is kept, and is the answer on return", async () => {
  const { candidateSessionToken } = await commands.startAttemptWithBreaks();
  await moveTo(candidateSessionToken, "SPOKEN");
  const element = placePlayer(candidateSessionToken);
  const said = () => textOf(element, "[data-phase]") ?? "";
  await recordASecond(element);
  const client = await candidateClient(candidateSessionToken);
  await client.takeBreak({ save: crypto.randomUUID() as SaveId });
  await expect.poll(() => headingOf(element)).toBe(ON_BREAK);
  (await whenShown(element, '[part="return"]')).click();
  await expect.poll(said).toBe("Your answer is recorded.");
  await expect
    .poll(async () => (await client.item()).responses["RESPONSE" as ResponseId])
    .toMatchObject({
      base: {
        file: { name: expect.stringMatching(/^recording\./) as unknown },
      },
    });
});
