/**
 * A recording under breaks, suspensions, and ends that come in any order.
 */
import { nextEvent } from "@provatia/browser-testing/events";
import {
  findThroughShadowRoots,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import {
  type CandidateClient,
  ProblemError,
  type ResponseId,
  type SaveId,
} from "@provatia/kernel-client";
import {
  attemptResult,
  resumeAttempt,
  suspendAttempt,
  terminateAttempt,
} from "@provatia/kernel-testing/management";
import {
  LIMIT_TEST_MILLISECONDS,
  LIMIT_WAIT_MILLISECONDS,
} from "@provatia/kernel-testing/waits";
import {
  ResponseChangedEvent,
  ResponseKeptEvent,
} from "@provatia/player-components";
import { ENGLISH } from "@provatia/player-components/locales";
import * as fc from "fast-check";
import { expect, onTestFinished, test, vi } from "vitest";
import { commands } from "vitest/browser";

import { AttemptCompletedEvent, AttemptLoadedEvent } from "../../src/index.ts";
import {
  candidateClient,
  endTest,
  interceptRequests,
  moveTo,
  noticesOf,
  placePlayer,
  recordASecond,
  recordRequests,
  textOf,
} from "./placed-player.ts";

/** How many sequences run, and how many of them at a time. */
const SEQUENCES = 36;
const AT_ONCE = 3;

/** What the candidate, another page, or a client does, or time that passes. */
type Step =
  | "take a break"
  | "break elsewhere"
  | "return"
  | "suspend"
  | "resume"
  | "end elsewhere"
  | "terminate"
  | number;

const steps = fc.array(
  fc.oneof(
    { weight: 4, arbitrary: fc.constantFrom<Step[]>(0, 50, 300, 1200) },
    {
      weight: 6,
      arbitrary: fc.constantFrom<Step[]>(
        "take a break",
        "break elsewhere",
        "return",
        "suspend",
        "resume",
      ),
    },
    {
      weight: 1,
      arbitrary: fc.constantFrom<Step[]>("end elsewhere", "terminate"),
    },
  ),
  { minLength: 2, maxLength: 9 },
);

/** Presses the control `part` of `element`, where it is shown. */
function press(element: HTMLElement, part: string): void {
  findThroughShadowRoots(element, `[part="${part}"]`)?.click();
}

/**
 * Presses what the candidate meets next on the way to the end of the test,
 * once their recording has begun.
 */
function pressTowardsEnd(element: HTMLElement): void {
  press(element, "return");
  const phase = findThroughShadowRoots(element, "[data-phase]");
  if (!["recording", "recorded"].includes(phase?.dataset["phase"] ?? "")) {
    return;
  }
  ['[part="end-test"]', 'button[part="check"]', '[part="place"]']
    .map((control) => findThroughShadowRoots(element, control))
    .find((control) => control?.checkVisibility() === true)
    ?.click();
}

/** Waits for `action`, which the kernel may refuse as the attempt stands. */
async function tried(action: Promise<unknown>): Promise<void> {
  await action.catch((error: unknown) => {
    // A command's refusal comes from Node.js as an error of its own.
    if (!(error instanceof ProblemError) && !String(error).includes("409")) {
      throw error;
    }
  });
}

/** Whether the attempt of `client` has ended. */
async function hasEnded(client: CandidateClient): Promise<boolean> {
  return (await client.state()).state === "completed";
}

/**
 * What became of the recording of an attempt in which `taken` happened, which
 * the candidate then ended if nobody had, `requests` telling what the page
 * sent.
 */
async function outcomeOf(
  taken: readonly Step[],
  requests: ReturnType<typeof recordRequests>,
) {
  const { attempt, candidateSessionToken } =
    await commands.startAttemptWithBreaks();
  await moveTo(candidateSessionToken, "SPOKEN");
  const element = placePlayer(candidateSessionToken);
  let begun = 0;
  element.addEventListener(ResponseChangedEvent.type, ({ state }) => {
    begun += state === "recording" ? 1 : 0;
  });
  let end: AttemptCompletedEvent | undefined;
  element.addEventListener(AttemptCompletedEvent.type, (event) => {
    end = event;
  });
  const client = await candidateClient(candidateSessionToken);
  await whenShown(element, "[data-phase]");
  let empty = 0;
  // The item, since a break takes it off the page before its recorder stops.
  findThroughShadowRoots(element, "provatia-item")?.addEventListener(
    ResponseKeptEvent.type,
    () => {
      empty += 1;
    },
  );
  for (const step of taken) {
    switch (step) {
      case "take a break":
        press(element, "break");
        await new Promise(requestAnimationFrame);
        press(element, "end-recording");
        break;
      case "break elsewhere":
        await tried(client.takeBreak({ save: crypto.randomUUID() as SaveId }));
        break;
      case "return":
        press(element, "return");
        break;
      case "suspend":
        await tried(suspendAttempt(attempt));
        break;
      case "resume":
        await tried(resumeAttempt(attempt));
        break;
      case "end elsewhere":
        await tried(client.end());
        break;
      case "terminate":
        await tried(terminateAttempt(attempt));
        break;
      default:
        await new Promise((resolve) => setTimeout(resolve, step));
    }
  }
  const isEndedForThem = await hasEnded(client);
  if (!isEndedForThem) {
    await tried(resumeAttempt(attempt));
    // A break asked for twice may start as the candidate asks for the end.
    await expect
      .poll(
        () => {
          pressTowardsEnd(element);
          return end;
        },
        { timeout: LIMIT_WAIT_MILLISECONDS },
      )
      .toBeDefined();
  }
  await expect
    .poll(() => end, { timeout: LIMIT_WAIT_MILLISECONDS })
    .toBeDefined();
  const { items } = (await attemptResult(attempt)) as {
    items: { key: string; responses: { RESPONSE?: { base?: unknown } } }[];
  };
  const uploads = requests()
    .filter(({ url }) => url.includes(attempt) && url.includes("/files?"))
    .map(({ url }) => new URL(url).searchParams.get("save"));
  // The spoken question is the third.
  const isTold = noticesOf(element).includes(
    ENGLISH.strings.notices.unsaved.ended({ first: 3, last: 3 }),
  );
  element.remove();
  return {
    isEndedForThem,
    // One that was stopped as it began holds nothing, and counts for none.
    begun: begun - empty,
    given: new Set(uploads).size,
    isKept:
      (items.find(({ key }) => key === "SPOKEN")?.responses.RESPONSE?.base ??
        null) !== null,
    isAllSaved: end?.allSaved,
    isTold,
  };
}

/**
 * player/rendering#Test ended while recording
 * player/rendering#Test ended by another while recording
 */
test(
  "whatever breaks, suspensions, and ends come while a candidate records, it records once, gives that once, and the candidate and the host are told where the kernel does not have it",
  async () => {
    const requests = recordRequests();
    await fc.assert(
      fc.property(
        fc.array(steps, { minLength: AT_ONCE, maxLength: AT_ONCE }),
        async (sequences) => {
          await Promise.all(
            sequences.map(async (taken) => {
              const outcome = await outcomeOf(taken, requests);
              const seen = `${JSON.stringify(taken)}: ${JSON.stringify(outcome)}`;
              expect(outcome.begun, seen).toBeLessThanOrEqual(1);
              expect(outcome.given, seen).toBeLessThanOrEqual(outcome.begun);
              if (outcome.isEndedForThem) {
                // Of one that holds nothing, only its beginning may be lost.
                const isLost =
                  outcome.begun === 1 ? !outcome.isKept : outcome.isTold;
                expect(outcome.isAllSaved, seen).toBe(!isLost);
                expect(outcome.isTold, seen).toBe(isLost);
              } else {
                // The candidate may end the test as the recording begins.
                expect(outcome, seen).toMatchObject({
                  given: outcome.begun,
                  isKept: outcome.begun === 1,
                  isAllSaved: true,
                  isTold: false,
                });
              }
            }),
          );
        },
      ),
      {
        // Each cause by itself, before those that come together.
        examples: [
          [[[300], [300, "suspend"], [300, "break elsewhere"]]],
          [
            [
              [300, "take a break"],
              [300, "end elsewhere"],
              [300, "terminate"],
            ],
          ],
        ],
        numRuns: SEQUENCES / AT_ONCE,
        endOnFailure: true,
      },
    );
  },
  LIMIT_TEST_MILLISECONDS,
);

/**
 * Suspends `attempt`, as a client does, once `end` has ended the recording in
 * `element`, whose recorder stops only after the page has learnt of the
 * suspension, and waits until the recording is given.
 */
async function suspendBeforeRecorderStops(
  attempt: string,
  element: HTMLElement,
  end: () => Promise<unknown>,
): Promise<void> {
  let stop: (() => void) | undefined;
  const stopping = vi
    .spyOn(MediaRecorder.prototype, "stop")
    .mockImplementation(function (this: MediaRecorder) {
      stop = () => {
        stopping.mockRestore();
        this.stop();
      };
    });
  onTestFinished(() => stopping.mockRestore());
  // A break takes the question out of the page, and what it reports with it.
  const recorded = nextEvent<ResponseChangedEvent>(
    await whenShown(element, "provatia-item"),
    ResponseChangedEvent.type,
  );
  await end();
  await expect.poll(() => stop).toBeDefined();
  await suspendAttempt(attempt);
  await expect
    .poll(() => noticesOf(element))
    .toContain(ENGLISH.strings.notices.suspendedUnsent);
  stop?.();
  expect((await recorded).state).toBe("recorded");
}

test("a recording that a suspension holds back as the candidate ends the test reaches the kernel before the end", async () => {
  const { attempt, candidateSessionToken } =
    await commands.startAttemptWithBreaks();
  await moveTo(candidateSessionToken, "SPOKEN");
  const element = placePlayer(candidateSessionToken);
  let end: AttemptCompletedEvent | undefined;
  element.addEventListener(AttemptCompletedEvent.type, (event) => {
    end = event;
  });
  await recordASecond(element);
  await suspendBeforeRecorderStops(attempt, element, () => endTest(element));
  await resumeAttempt(attempt);
  await expect
    .poll(() => end, { timeout: LIMIT_WAIT_MILLISECONDS })
    .toMatchObject({ allSaved: true });
  const { items } = (await attemptResult(attempt)) as {
    items: { key: string; responses: { RESPONSE?: unknown } }[];
  };
  expect(items.find(({ key }) => key === "SPOKEN")?.responses.RESPONSE).toEqual(
    { base: { file: expect.anything() as unknown } },
  );
});

/**
 * A player that has recorded for a second, in a new attempt with breaks:
 * `begun` tells how many recordings it has begun.
 */
async function placeRecording() {
  const { attempt, candidateSessionToken } =
    await commands.startAttemptWithBreaks();
  await moveTo(candidateSessionToken, "SPOKEN");
  const element = placePlayer(candidateSessionToken);
  let begun = 0;
  element.addEventListener(ResponseChangedEvent.type, ({ state }) => {
    begun += state === "recording" ? 1 : 0;
  });
  await recordASecond(element);
  return {
    attempt,
    candidateSessionToken,
    element,
    client: await candidateClient(candidateSessionToken),
    begun: () => begun,
  };
}

/** Waits until the kernel holds a recording, which `element` tells of. */
async function expectRecorded(
  client: CandidateClient,
  element: HTMLElement,
): Promise<void> {
  await expect
    .poll(async () => (await client.item()).responses["RESPONSE" as ResponseId])
    .toEqual({ base: { file: expect.anything() as unknown } });
  expect((await whenShown(element, "[data-phase]")).dataset["phase"]).toBe(
    "recorded",
  );
}

/** Has the next recorder hand nothing over, as one stopped as it starts. */
function recordNothingOnce(): void {
  const starting = vi
    .spyOn(MediaRecorder.prototype, "start")
    .mockImplementationOnce(function (this: MediaRecorder) {
      this.start();
      this.pause();
    });
  onTestFinished(() => starting.mockRestore());
}

/**
 * player/rendering#Time limit while recording
 * player/shell#Save state while the candidate speaks
 * player/shell#Leaving while recording
 */
test(
  "a recording that the time of its question cuts short is shown as being saved from its start, as which the page is left only once confirmed, and saved before that time ends",
  { timeout: LIMIT_TEST_MILLISECONDS },
  async () => {
    const { attempt, candidateSessionToken } =
      await commands.startTimedQuestion("max-time", 8, "spoken");
    const element = placePlayer(candidateSessionToken);
    await whenShown(element, '[data-phase="recording"]');
    const state = () => textOf(element, '[part="status"]');
    await expect.poll(state).toBe(ENGLISH.strings.save.saving);
    const leaving = new Event("beforeunload", { cancelable: true });
    window.dispatchEvent(leaving);
    expect(leaving.defaultPrevented).toBe(true);
    await whenShown(element, '[data-phase="recorded"]');
    await expect.poll(state).toBe(ENGLISH.strings.save.saved);
    expect(textOf(element, '[slot="prompt"]')).toBe("Describe your town.");
    await expect
      .poll(() => textOf(element, '[slot="prompt"]'), {
        timeout: LIMIT_WAIT_MILLISECONDS,
      })
      .toBe("Which planet is the largest?");
    await terminateAttempt(attempt);
    const { items } = (await attemptResult(attempt)) as {
      items: { key: string; responses: { RESPONSE?: unknown } }[];
    };
    expect(items.find(({ key }) => key === "I1")?.responses.RESPONSE).toEqual({
      base: { file: expect.anything() as unknown },
    });
  },
);

/** player/rendering#Break as the recording starts */
test("a recording that a break ends before it holds anything is no answer lost, and is made on return", async () => {
  recordNothingOnce();
  const { client, element, begun } = await placeRecording();
  await client.takeBreak({ save: crypto.randomUUID() as SaveId });
  (await whenShown(element, '[part="return"]')).click();
  await expect.poll(begun).toBe(2);
  expect(noticesOf(element)).not.toContain(
    ENGLISH.strings.notices.unsaved.closed({ first: 3, last: 3 }),
  );
});

test("a recording that the end of the attempt ends before it holds anything is no answer lost, however late its recorder stops", async () => {
  recordNothingOnce();
  const { client, element } = await placeRecording();
  // Once the kernel tells the player no more, at which it would tell the end.
  const stopping = vi
    .spyOn(MediaRecorder.prototype, "stop")
    .mockImplementationOnce(function (this: MediaRecorder) {
      setTimeout(() => this.stop(), 500);
    });
  onTestFinished(() => stopping.mockRestore());
  const completed = nextEvent<AttemptCompletedEvent>(
    element,
    AttemptCompletedEvent.type,
  );
  await client.end();
  expect((await completed).allSaved).toBe(true);
});

/**
 * player/rendering#Page closed after a suspension ended the recording
 * player/rendering#Answer again after a pause
 */
test("a recording that a suspension ends is given, where the page is closed before the attempt resumes too, after which the candidate may answer again in its place", async () => {
  const { attempt, candidateSessionToken, client, element } =
    await placeRecording();
  const recorded = nextEvent<ResponseChangedEvent>(
    element,
    ResponseChangedEvent.type,
  );
  await suspendAttempt(attempt);
  const { state } = await recorded;
  expect(state).toMatch(/^cut \d/);
  element.remove();
  const again = placePlayer(candidateSessionToken);
  await resumeAttempt(attempt);
  await expectRecorded(client, again);
  // By which another page, or another device, lets them answer again too.
  expect((await client.item()).portable_custom_interactions[0]?.state).toMatch(
    /^cut \d/,
  );
  const first = (await client.item()).responses["RESPONSE" as ResponseId];
  (await whenShown(again, '[part="recording"] button')).click();
  await recordASecond(again);
  // One that the candidate leaves counts where it is the longer.
  const [, seconds] = /^cut ([\d.]+)/.exec(state ?? "") ?? [];
  await new Promise((resolve) => {
    setTimeout(resolve, 1000 * Number(seconds));
  });
  await endTest(again);
  const spoken = async () => {
    const { items } = (await attemptResult(attempt)) as {
      items: { key: string; responses: { RESPONSE?: unknown } }[];
    };
    return items.find(({ key }) => key === "SPOKEN")?.responses.RESPONSE;
  };
  await expect
    .poll(spoken)
    .toEqual({ base: { file: expect.anything() as unknown } });
  expect(await spoken()).not.toEqual(first);
});

/** player/rendering#Attempt suspended as a break ends the recording */
test("a recording that a break ends is given, and no other begun, where a client suspends the attempt before the recorder has stopped", async () => {
  const { attempt, client, element, begun } = await placeRecording();
  await suspendBeforeRecorderStops(attempt, element, () =>
    client.takeBreak({ save: crypto.randomUUID() as SaveId }),
  );
  await resumeAttempt(attempt);
  (await whenShown(element, '[part="return"]')).click();
  await expectRecorded(client, element);
  expect(begun()).toBe(1);
});

/**
 * player/rendering#Attempt suspended while recording
 * player/shell#Attempt ended a moment after a pause
 */
test("a recording that a suspension ends is in the kernel before the player says that the answers are kept, and counts where the attempt ends before it resumes", async () => {
  const { attempt, element } = await placeRecording();
  await suspendAttempt(attempt);
  await expect
    .poll(() => noticesOf(element))
    .toEqual([ENGLISH.strings.notices.suspended]);
  const completed = nextEvent<AttemptCompletedEvent>(
    element,
    AttemptCompletedEvent.type,
  );
  await terminateAttempt(attempt);
  expect((await completed).allSaved).toBe(true);
  expect(noticesOf(element)).toEqual([]);
  const { items } = (await attemptResult(attempt)) as {
    items: { key: string; responses: { RESPONSE?: unknown } }[];
  };
  expect(items.find(({ key }) => key === "SPOKEN")?.responses.RESPONSE).toEqual(
    { base: { file: expect.anything() as unknown } },
  );
});

/** player/shell#Attempt ended while it is suspended */
test("a recording that a break ends is told as not saved where it has not reached the kernel as the attempt ends while a client has it suspended", async () => {
  const uploading = Promise.withResolvers<undefined>();
  interceptRequests(
    ({ url }) => url.includes("/files?"),
    async (send) => {
      await uploading.promise;
      return send();
    },
  );
  const { attempt, client, element } = await placeRecording();
  await suspendBeforeRecorderStops(attempt, element, () =>
    client.takeBreak({ save: crypto.randomUUID() as SaveId }),
  );
  const completed = nextEvent<AttemptCompletedEvent>(
    element,
    AttemptCompletedEvent.type,
  );
  await terminateAttempt(attempt);
  uploading.resolve(undefined);
  expect((await completed).allSaved).toBe(false);
  await expect
    .poll(() => noticesOf(element))
    .toEqual([ENGLISH.strings.notices.unsaved.ended({ first: 3, last: 3 })]);
});

test("a player that opens another attempt while a suspension holds back the end of the first ends the other", async () => {
  const { attempt, candidateSessionToken } =
    await commands.startAttemptWithBreaks();
  await moveTo(candidateSessionToken, "SPOKEN");
  const other = await commands.startAttemptWithBreaks();
  await moveTo(other.candidateSessionToken, "SPOKEN");
  const element = placePlayer(candidateSessionToken);
  let end: AttemptCompletedEvent | undefined;
  element.addEventListener(AttemptCompletedEvent.type, (event) => {
    end = event;
  });
  await recordASecond(element);
  // The recording takes until the other attempt is open to be read.
  const read = Promise.withResolvers<undefined>();
  const reading = vi
    .spyOn(Blob.prototype, "arrayBuffer")
    .mockImplementation(async function (this: Blob) {
      await read.promise;
      return new Response(this).arrayBuffer();
    });
  onTestFinished(() => reading.mockRestore());
  await endTest(element);
  await expect.poll(() => reading.mock.calls.length).toBe(1);
  await suspendAttempt(attempt);
  await expect
    .poll(() => noticesOf(element))
    .toContain(ENGLISH.strings.notices.suspendedUnsent);
  const opened = new Promise((resolve) => {
    element.addEventListener(AttemptLoadedEvent.type, resolve);
  });
  element.token = other.candidateSessionToken;
  await opened;
  read.resolve(undefined);
  await expect
    .poll(
      () => {
        pressTowardsEnd(element);
        return end;
      },
      { interval: 200, timeout: LIMIT_WAIT_MILLISECONDS },
    )
    .toMatchObject({ attempt: other.attempt, allSaved: true });
});

test("a recording that a suspension holds back is kept, and not told as lost, where a break starts before the page learns of its end", async () => {
  const { attempt, candidateSessionToken } =
    await commands.startAttemptWithBreaks();
  await moveTo(candidateSessionToken, "SPOKEN");
  // The page is told of no change between the two that the test makes.
  let isChanging = false;
  const changed = Promise.withResolvers<undefined>();
  interceptRequests(
    ({ url }) => url.includes("/state"),
    async (send) => {
      const answer = await send();
      if (!isChanging) {
        return answer;
      }
      await changed.promise;
      return send();
    },
  );
  const element = placePlayer(candidateSessionToken);
  await recordASecond(element);
  await suspendAttempt(attempt);
  await expect
    .poll(() => noticesOf(element))
    .toContain(ENGLISH.strings.notices.suspended);
  const client = await candidateClient(candidateSessionToken);
  isChanging = true;
  await resumeAttempt(attempt);
  await client.takeBreak({ save: crypto.randomUUID() as SaveId });
  changed.resolve(undefined);
  (await whenShown(element, '[part="return"]')).click();
  await expect
    .poll(async () => (await client.item()).responses["RESPONSE" as ResponseId])
    .toEqual({ base: { file: expect.anything() as unknown } });
  expect(noticesOf(element)).not.toContain(
    ENGLISH.strings.notices.unsaved.closed({ first: 3, last: 3 }),
  );
});
