import * as fc from "fast-check";
import { expect, inject, test, vi } from "vitest";

import type {
  AttemptId,
  ItemKey,
  QtiValue,
  ResponseId,
  SavedResponses,
} from "@provatia/kernel-client";
import {
  AttemptController,
  memoryStore,
  type Refusal,
  type Snapshot,
} from "../src/index.ts";
import { takeWholePauses } from "./retries.ts";
import {
  ATTEMPT,
  CANDIDATE_SESSION_TOKEN,
  FIRST_ITEM,
  RESPONSE,
  ScriptedKernel,
  SECOND_ITEM,
} from "./scripted-kernel.ts";
import { type Fate, PROMPT, UnreliableNetwork } from "./unreliable-network.ts";

takeWholePauses();

// A browser reads the body of an answer in a task of its own, which the
// tests' clock does not wait for.
const testInNode = test.runIf(inject("environment") === "node");

/** What the candidate, another page, or a client does, or time that passes. */
type Step =
  | "answer"
  | "answer elsewhere"
  | "next"
  | "previous"
  | "submit"
  | "end"
  | "take a break"
  | "take the break back"
  | "return"
  | "open again"
  | "reconnect"
  | "suspend"
  | "resume"
  | "terminate"
  | "time ends"
  | number;

const steps = fc.array(
  fc.oneof(
    { weight: 6, arbitrary: fc.constant<Step>("answer") },
    { weight: 4, arbitrary: fc.constantFrom<Step[]>(10, 500, 1500, 40_000) },
    {
      weight: 6,
      arbitrary: fc.constantFrom<Step[]>(
        "answer elsewhere",
        "next",
        "previous",
        "submit",
        "take a break",
        "take the break back",
        "return",
        "reconnect",
        "open again",
        "open again",
      ),
    },
    {
      weight: 1,
      arbitrary: fc.constantFrom<Step[]>(
        "suspend",
        "resume",
        "resume",
        "end",
        "terminate",
        "time ends",
        "time ends",
      ),
    },
  ),
  { maxLength: 16 },
);

/** Lost, prompt, slower than a pause, or slower than a request's timeout. */
const time = fc.constantFrom(0, 0, 0, 20, 2000, 35_000, undefined);

const fates: fc.Arbitrary<Fate[]> = fc.array(
  fc.record({
    there: time,
    again: fc.constantFrom(undefined, undefined, 0, 700, 50_000),
    back: time,
  }),
  { maxLength: 24 },
);

/** The responses each of the two items declares. */
const RESPONSES: readonly ResponseId[] = [RESPONSE];

/** The response whose value is the identifier `value`. */
function identifier(value: string): QtiValue {
  return { base: { identifier: value } };
}

/** The identifier `value`, a response of the stand-in, holds. */
function valueOf(value: QtiValue | undefined): string {
  return String(
    value !== undefined && "base" in value && value.base?.["identifier"],
  );
}

/** A response to an item, as the candidate and the kernel have it. */
interface Answered {
  readonly item: ItemKey;
  readonly response: ResponseId;
  /** The values the candidate gave, in order. */
  readonly given: string[];
  /** The value in the kernel's last answer about the item. */
  told?: string;
}

/** An attempt at a kernel, and the pages the candidate opens it in. */
class Candidate {
  /** Whether the candidate answers in portable custom interactions. */
  readonly isPortable: boolean;
  readonly kernel = new ScriptedKernel(RESPONSES);
  readonly network: UnreliableNetwork;
  readonly answers: readonly Answered[] = [FIRST_ITEM, SECOND_ITEM].flatMap(
    (item) => RESPONSES.map((response) => ({ item, response, given: [] })),
  );
  /** How many moves the candidate asked for. */
  asked = 0;
  /** How many breaks the candidate asked for. */
  breaksAsked = 0;
  /** Whether they took the last one back on the page that asked for it. */
  hasTakenBreakBack = false;
  /** How many submissions the candidate asked for, and was told were made. */
  readonly submissions = { asked: 0, made: 0 };
  /** The values a page showed as refused, and those it showed as saved. */
  readonly refused = new Set<string>();
  readonly saved = new Set<string>();
  /**
   * The refusals a page showed of a value that the device no longer held, as
   * the page that learnt of the attempt's end was closed before the kernel
   * answered the save.
   */
  readonly unnamed = new Set<Refusal>();
  readonly #store = memoryStore();
  #page = new AbortController();
  #controller: AttemptController | undefined;
  #count = 0;

  constructor(
    fates: readonly Fate[],
    isPortable = false,
    refused: readonly string[] = [],
  ) {
    this.isPortable = isPortable;
    this.kernel.isPortable = isPortable;
    this.kernel.refuses = (value) => refused.includes(valueOf(value));
    this.kernel.takesItemsLeft = true;
    this.kernel.endsWaits = true;
    this.kernel.secondsOfBreaks = 3600;
    this.kernel.assetValidSeconds = 100_000;
    this.network = new UnreliableNetwork(this.kernel.fetch, fates);
  }

  get snapshot(): Snapshot | undefined {
    return this.#controller?.snapshot;
  }

  /** The values the device holds. */
  async held(): Promise<unknown[]> {
    const { saves } = await this.#store.list(ATTEMPT as AttemptId);
    return saves.map(({ value }) => value);
  }

  /** Closes the page, and opens the attempt in another of the device. */
  open(): void {
    this.close();
    this.#controller = undefined;
    this.hasTakenBreakBack = false;
    const page = new AbortController();
    this.#page = page;
    AttemptController.open(
      {
        baseUrl: "https://kernel.example",
        candidateSessionToken: CANDIDATE_SESSION_TOKEN,
        fetch: this.#fetch,
      },
      { store: this.#store, signal: page.signal },
    ).then(
      (controller) => {
        if (!page.signal.aborted) {
          this.#controller = controller;
          controller.subscribe((snapshot) => this.#see(snapshot));
          this.#see(controller.snapshot);
        }
      },
      (error: unknown) => {
        if (!page.signal.aborted) {
          throw error;
        }
      },
    );
  }

  close(): void {
    this.#page.abort();
  }

  async take(step: Step): Promise<void> {
    if (typeof step === "number") {
      await vi.advanceTimersByTimeAsync(step);
      return;
    }
    const controller = this.#controller;
    // An operation refused tells whoever asked for it.
    const ignore = () => undefined;
    switch (step) {
      case "answer":
        this.#answer(RESPONSE);
        break;
      case "answer elsewhere": {
        const value = this.#value();
        this.kernel.answerElsewhere(
          identifier(value),
          this.isPortable ? value : undefined,
        );
        break;
      }
      case "next":
      case "previous":
        this.asked += 1;
        controller?.navigate({ move: step }).catch(ignore);
        break;
      case "submit":
        if (controller !== undefined) {
          this.submissions.asked += 1;
          controller.submit().then(() => {
            this.submissions.made += 1;
          }, ignore);
        }
        break;
      case "end":
        controller?.end().catch(ignore);
        break;
      case "take a break":
        if (controller !== undefined) {
          this.breaksAsked += 1;
          this.hasTakenBreakBack = false;
          controller.takeBreak().catch(ignore);
        }
        break;
      case "take the break back":
        if (controller?.snapshot.breaks?.state === "asked_for") {
          this.hasTakenBreakBack = true;
          controller.takeBreakBack();
        }
        break;
      case "return":
        controller?.returnFromBreak().catch(ignore);
        break;
      case "open again":
        this.open();
        break;
      case "reconnect":
        controller?.reconnect();
        break;
      case "suspend":
        this.kernel.suspend();
        break;
      case "resume":
        this.kernel.resume();
        break;
      case "terminate":
        this.kernel.terminate();
        break;
      case "time ends":
        this.kernel.endTime();
        break;
    }
    await vi.advanceTimersByTimeAsync(0);
  }

  /** Asks the network, and notes the responses a page is told of. */
  readonly #fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
    const answer = await this.network.fetch(input, init);
    const told = (await answer.clone().json()) as Partial<SavedResponses>;
    for (const response of told.responses === undefined ? [] : RESPONSES) {
      this.#answered(told.item, response).told = valueOf(
        told.responses?.[response],
      );
    }
    return answer;
  };

  #answered(item: ItemKey | undefined, response: ResponseId): Answered {
    const answered = this.answers.find(
      (other) => other.item === item && other.response === response,
    );
    if (answered === undefined) {
      throw new Error(`no item on screen declares ${response}`);
    }
    return answered;
  }

  #value(): string {
    this.#count += 1;
    return `answer-${this.#count}`;
  }

  #answer(response: ResponseId): void {
    const item = this.snapshot?.item?.item;
    if (item !== undefined && this.snapshot?.state === "in_progress") {
      const value = this.#value();
      this.#answered(item, response).given.push(value);
      this.#controller?.respond(
        item,
        response,
        identifier(value),
        this.isPortable ? value : undefined,
      );
    }
  }

  /** Checks what `snapshot` tells the candidate against the kernel. */
  #see({ item, responses, saves, refusals, breaks }: Snapshot): void {
    if (breaks?.state === "running") {
      expect(item).toBeUndefined();
    }
    for (const refusal of refusals) {
      const value = valueOf(refusal.value);
      if (value === "undefined") {
        this.unnamed.add(refusal);
      } else {
        this.refused.add(value);
      }
    }
    for (const response of item === undefined ? [] : RESPONSES) {
      if (saves[response] === "saved") {
        this.saved.add(valueOf(responses[response]));
      }
    }
  }
}

/** Checks what became of the values given, once all have been answered. */
function check({
  kernel,
  isPortable,
  asked,
  breaksAsked,
  submissions,
  answers,
  refused,
  saved,
  unnamed,
  snapshot,
}: Candidate): void {
  expect(snapshot).toMatchObject({ state: kernel.state, isHolding: false });
  const applied = kernel.applied.flatMap(({ responses }) =>
    Object.values(responses).map(valueOf),
  );
  expect(new Set(applied).size).toBe(applied.length);
  for (const { item, response, given, told } of answers) {
    const recorded = applied.filter((value) => given.includes(value));
    expect(recorded).toEqual(given.filter((value) => recorded.includes(value)));
    if (!kernel.isClosed(item)) {
      expect(recorded.at(-1)).toBe(
        given.findLast((value) => !kernel.refuses(identifier(value))),
      );
    }
    // The candidate was told where the kernel lacks the last, if not what it
    // was.
    const last = given.at(-1);
    if (last !== undefined && last !== recorded.at(-1)) {
      expect(
        refused.has(last) ||
          [...unnamed].some(
            (refusal) => refusal.item === item && refusal.response === response,
          ),
      ).toBe(true);
    }
    if (
      item === snapshot?.item?.item &&
      snapshot.saves[response] !== "refused"
    ) {
      const shown = valueOf(snapshot.responses[response]);
      expect(shown).toBe(told);
      expect(snapshot.states[response]).toBe(
        isPortable && shown !== "undefined" ? shown : undefined,
      );
    }
  }
  expect(applied).toEqual(expect.arrayContaining([...saved]));
  expect(kernel.submissions.size).toBeLessThanOrEqual(submissions.asked);
  expect(kernel.submissions.size).toBeGreaterThanOrEqual(submissions.made);
  expect(kernel.moves.size).toBeLessThanOrEqual(asked);
  expect(kernel.breaks.length).toBeLessThanOrEqual(breaksAsked);
}

/** player/attempt-controller#Answer changed on another device */
testInNode(
  "a save acknowledged with a later answer of another device shows that answer",
  async () => {
    vi.useFakeTimers();
    // The session, the item, the waiting request, and the save.
    const candidate = new Candidate([
      PROMPT,
      PROMPT,
      PROMPT,
      { ...PROMPT, back: undefined },
    ]);
    try {
      candidate.open();
      await candidate.take(10);
      await candidate.take("answer");
      await candidate.take(10);
      await candidate.take("answer elsewhere");
      await candidate.take(1000);
      expect(candidate.snapshot).toMatchObject({
        saves: { [RESPONSE]: "saved" },
        responses: { [RESPONSE]: identifier("answer-2") },
      });
    } finally {
      candidate.close();
    }
  },
);

/** player/attempt-controller#Portable custom interaction changed on another device */
testInNode(
  "a save of a portable custom interaction acknowledged with a later answer shows that answer with its state",
  async () => {
    vi.useFakeTimers();
    // The session, the item, the waiting request, and the save.
    const candidate = new Candidate(
      [PROMPT, PROMPT, PROMPT, { ...PROMPT, back: undefined }],
      true,
    );
    try {
      candidate.open();
      await candidate.take(10);
      await candidate.take("answer");
      await candidate.take(10);
      await candidate.take("answer elsewhere");
      await candidate.take(40_000);
      expect(candidate.snapshot).toMatchObject({
        saves: { [RESPONSE]: "saved" },
        responses: { [RESPONSE]: identifier("answer-2") },
        states: { [RESPONSE]: "answer-2" },
      });
    } finally {
      candidate.close();
    }
  },
);

/** player/attempt-controller#Page closed before the end was answered */
testInNode(
  "an answer that the end of the attempt overtakes is told of once the attempt is opened again, and not kept",
  async () => {
    vi.useFakeTimers();
    const lost = { ...PROMPT, there: undefined };
    // The session, the item, the waiting request, which tells of the end,
    // and the save, then the review and the save again.
    const candidate = new Candidate([PROMPT, PROMPT, PROMPT, lost, lost, lost]);
    try {
      candidate.open();
      await candidate.take(10);
      await candidate.take("answer");
      await candidate.take("answer");
      await candidate.take("terminate");
      await candidate.take(10);
      expect(candidate.snapshot).toMatchObject({
        state: "completed",
        isHolding: true,
      });
      expect(await candidate.held()).toEqual([{ base: null }]);
      candidate.open();
      await candidate.take(40_000);
      expect(candidate.snapshot).toMatchObject({
        state: "completed",
        hasRefused: true,
        refusals: [{ item: FIRST_ITEM, value: { base: null } }],
      });
      expect(await candidate.held()).toEqual([]);
    } finally {
      candidate.close();
    }
  },
);

/** player/attempt-controller#Submission that never arrived */
testInNode(
  "a submission that is lost before another page changes the item is refused, and shows that change",
  async () => {
    vi.useFakeTimers();
    // The session, the item, the waiting request, and the submission.
    const candidate = new Candidate([
      PROMPT,
      PROMPT,
      PROMPT,
      { ...PROMPT, there: undefined },
    ]);
    try {
      candidate.open();
      await candidate.take(10);
      await candidate.take("submit");
      await candidate.take("answer elsewhere");
      await candidate.take(40_000);
      expect(candidate.submissions).toEqual({ asked: 1, made: 0 });
      expect(candidate.kernel.submissions.size).toBe(0);
      expect(candidate.snapshot?.responses).toEqual({
        [RESPONSE]: identifier("answer-1"),
      });
      await candidate.take("submit");
      await candidate.take(10);
      expect(candidate.submissions.made).toBe(1);
      expect(candidate.kernel.submissions.size).toBe(1);
    } finally {
      candidate.close();
    }
  },
);

/** player/attempt-controller#Save sent again */
testInNode(
  "over a network that loses, delays, and doubles, the last answer that the kernel takes is recorded, once, and one it does not take is shown as refused",
  async () => {
    await fc.assert(
      fc.property(
        steps,
        fates,
        fc.boolean(),
        fc.array(fc.integer({ min: 1, max: 8 })),
        async (taken, network, isPortable, tooLong) => {
          vi.useFakeTimers();
          const candidate = new Candidate(
            network,
            isPortable,
            tooLong.map((count) => `answer-${count}`),
          );
          try {
            candidate.open();
            await vi.advanceTimersByTimeAsync(0);
            for (const step of taken) {
              await candidate.take(step);
            }
            candidate.network.recover();
            candidate.kernel.resume();
            // Past the longest delay, timeout, and pause.
            await vi.advanceTimersByTimeAsync(300_000);
            expect(candidate.snapshot?.state).toBe(candidate.kernel.state);
            if (candidate.hasTakenBreakBack) {
              expect(candidate.kernel.isOnBreak).toBe(false);
            }
            await candidate.take("return");
            await vi.advanceTimersByTimeAsync(300_000);
            check(candidate);
          } finally {
            candidate.close();
            await vi.advanceTimersByTimeAsync(100_000);
            vi.useRealTimers();
          }
        },
      ),
      {
        numRuns: inject("sequences"),
        examples: [
          // The answer to the break arrives once a client has ended it.
          [
            [10, "take a break", "end", "answer"],
            [PROMPT, PROMPT, { ...PROMPT, back: 2000 }],
            false,
            [],
          ],
        ],
      },
    );
  },
);
