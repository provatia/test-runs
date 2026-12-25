/**
 * The waiting requests of the kernel: how soon one on `kernel-1` is answered
 * after a change made through `kernel-2`, and what many cost an instance.
 */
import { setTimeout as sleep } from "node:timers/promises";
import { readEvents } from "@provatia/kernel-testing/event-log";
import { forEachOf } from "@provatia/platform-testing/examinations";

import type { Check } from "../lib/check.ts";
import { ADDRESSES, query } from "../lib/environment.ts";
import {
  type Delivery,
  issueCredential,
  prepareDelivery,
  send,
  SMALL_TEST_ITEMS,
  startAttempt,
} from "../lib/kernel.ts";
import { answered, holdWaiting, WAIT_SECONDS } from "../lib/waits.ts";

/** How long a request waits before the change, so that it is open by then. */
const OPEN_MILLISECONDS = 500;

/** The path that waits for a change to `attempt` from its version now. */
async function statePath(attempt: string, token: string): Promise<string> {
  const path = `/v1/attempts/${attempt}/state`;
  const { version } = await send(token, "GET", path);
  return `${path}?seen=${String(version)}&wait=${String(WAIT_SECONDS)}`;
}

/** The path that waits for an event after the latest of the tenant. */
async function eventsPath(credential: string): Promise<string> {
  const log = await readEvents(ADDRESSES["kernel-1"], credential);
  return `/v1/events?after=${log.position ?? ""}&wait=${String(WAIT_SECONDS)}`;
}

/** The milliseconds from a suspension, or an end, to the candidate's answer. */
async function followState(
  delivery: Delivery,
  candidate: string,
  change: "suspension" | "end",
): Promise<number> {
  const { attempt, candidateSessionToken: token } = await startAttempt(
    delivery,
    candidate,
  );
  const answer = send(token, "GET", await statePath(attempt, token)).then(
    ({ state }) => ({ state, at: performance.now() }),
  );
  await sleep(OPEN_MILLISECONDS);
  await send(
    change === "end" ? token : delivery.credential,
    "POST",
    `/v1/attempts/${attempt}/${change}`,
    undefined,
    "kernel-2",
  );
  const changed = performance.now();
  const { state, at } = await answer;
  if (state !== (change === "end" ? "completed" : "suspended")) {
    throw new Error(`the waiting request returned the state ${String(state)}`);
  }
  return at - changed;
}

/**
 * Completes an attempt through `kernel-2` while a client's read of the event
 * log waits on `kernel-1`, once `before` is done: the time of the
 * completion's response, and of the answer to the read, which must return it.
 */
async function completeWhileReading(
  delivery: Delivery,
  candidate: string,
  before?: () => Promise<void>,
): Promise<{ readonly change: number; readonly answer: Promise<number> }> {
  const { attempt, candidateSessionToken: token } = await startAttempt(
    delivery,
    candidate,
  );
  const path = await eventsPath(delivery.credential);
  const answer = send(delivery.credential, "GET", path).then(({ data }) => {
    const at = Date.now();
    const [event] = data as { type: string }[];
    if (event?.type !== "attempt.completed") {
      throw new Error("the waiting read did not return the completion");
    }
    return at;
  });
  await sleep(OPEN_MILLISECONDS);
  await before?.();
  await send(
    token,
    "POST",
    `/v1/attempts/${attempt}/end`,
    undefined,
    "kernel-2",
  );
  return { change: Date.now(), answer };
}

/** The milliseconds from a completion to a client's read of its event. */
async function followEvents(
  delivery: Delivery,
  candidate: string,
): Promise<number> {
  const { answer, change } = await completeWhileReading(delivery, candidate);
  return (await answer) - change;
}

/**
 * The milliseconds from the end of a transaction that holds the log, as one
 * that has recorded an event does, to a client's read of the event of a
 * completion made 5 s before it, while the transaction was open.
 */
async function followEventsHeld(
  delivery: Delivery,
  candidate: string,
): Promise<number> {
  let held: Promise<string[][]> | undefined;
  const { answer } = await completeWhileReading(
    delivery,
    candidate,
    async () => {
      held = query(
        `BEGIN; SELECT pg_advisory_xact_lock(0, 0); SELECT pg_sleep(6);
         SELECT extract(epoch FROM clock_timestamp()) * 1000; COMMIT`,
      );
      // The transaction is open within the second it lasts beyond the 5.
      await sleep(1000);
    },
  );
  const answered = await answer;
  // Read just before the commit, from the server's clock, which a container
  // runtime keeps within milliseconds of the host's.
  const ended = Number((await held)?.at(-1)?.[0]);
  if (answered < ended) {
    throw new Error("the read was answered while the transaction was open");
  }
  return answered - ended;
}

/** `measure` for `count` candidates, one after another. */
async function times(
  count: number,
  name: string,
  measure: (candidate: string) => Promise<number>,
): Promise<number[]> {
  const measured: number[] = [];
  for (let number = 1; number <= count; number += 1) {
    measured.push(await measure(`${name}-${String(number)}`));
  }
  return measured;
}

export const promptAnswers: Check = {
  environment: "kernel",
  async measure(short) {
    const delivery = await prepareDelivery({ items: SMALL_TEST_ITEMS });
    // A delay that one answer in 30 suffers is among 100 with 97 %.
    const [states, events, held] = short ? [3, 3, 1] : [100, 20, 5];
    return [
      answered(
        "`kernel/performance#Suspension seen on another instance`",
        await times(states, "suspended", (candidate) =>
          followState(delivery, candidate, "suspension"),
        ),
        50,
      ),
      answered(
        "`kernel/performance#Ending seen on another instance`",
        await times(states, "ended", (candidate) =>
          followState(delivery, candidate, "end"),
        ),
        50,
      ),
      answered(
        "`kernel/performance#Completion seen on another instance`",
        await times(events, "completed", (candidate) =>
          followEvents(delivery, candidate),
        ),
        1000,
      ),
      answered(
        "`kernel/performance#Event behind an open transaction`",
        await times(held, "held", (candidate) =>
          followEventsHeld(delivery, candidate),
        ),
        1000,
      ),
    ];
  },
};

export const waitingRequests: Check = {
  environment: "kernel",
  async measure(short) {
    const delivery = await prepareDelivery({ items: SMALL_TEST_ITEMS });
    const numbers = (count: number) =>
      Array.from({ length: count }, (_, index) => String(index + 1));
    const candidates = await holdWaiting(
      "`kernel/performance#Ten thousand waiting candidates`",
      "kernel-1",
      await forEachOf(numbers(short ? 100 : 10_000), async (candidate) => {
        const { attempt, candidateSessionToken: bearerToken } =
          await startAttempt(delivery, candidate);
        return { path: await statePath(attempt, bearerToken), bearerToken };
      }),
    );
    const path = await eventsPath(delivery.credential);
    const clients = await holdWaiting(
      "`kernel/performance#A thousand clients following the event log`",
      "kernel-1",
      await forEachOf(numbers(short ? 50 : 1000), async () => ({
        path,
        bearerToken: await issueCredential(delivery.tenant, ["events:read"]),
      })),
    );
    return [candidates, clients];
  },
};
