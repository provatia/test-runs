/**
 * The waiting requests of the kernel: how soon one on `kernel-1` is answered
 * after a change made through `kernel-2`, and what many cost an instance.
 */
import { spawn } from "node:child_process";
import { once } from "node:events";
import { setTimeout as sleep } from "node:timers/promises";
import { readEvents } from "@provatia/kernel-testing/event-log";
import { forEachOf } from "@provatia/platform-testing/examinations";

import type { Check } from "../lib/check.ts";
import { ADDRESSES, COMPOSE } from "../lib/environment.ts";
import {
  type Delivery,
  issueCredential,
  prepareDelivery,
  send,
  SMALL_TEST_ITEMS,
  startAttempt,
  startAttempts,
} from "../lib/kernel.ts";
import { answered, delay, holdWaiting, WAIT_SECONDS } from "../lib/waits.ts";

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
  const { id, token } = await startAttempt(delivery, candidate);
  const path = await statePath(id, token);
  return delay(
    async () => {
      const { state } = await send(token, "GET", path);
      if (state !== (change === "end" ? "completed" : "suspended")) {
        throw new Error(
          `the waiting request returned the state ${String(state)}`,
        );
      }
    },
    () =>
      send(
        change === "end" ? token : delivery.credential,
        "POST",
        `/v1/attempts/${id}/${change}`,
        undefined,
        "kernel-2",
      ),
  );
}

/**
 * Opens a transaction that holds the event log, as one that has recorded an
 * event does, and returns what commits it.
 */
async function holdEventLog(): Promise<() => void> {
  const psql = spawn(
    "docker",
    [
      ...COMPOSE,
      ...["exec", "-T", "postgres", "psql", "--username=provatia", "--quiet"],
    ],
    { stdio: ["pipe", "pipe", "inherit"], timeout: 60_000 },
  );
  psql.stdin.write("BEGIN;\nSELECT pg_advisory_xact_lock(0, 0);\n");
  // What psql prints first is the row of the lock, once it is held.
  await once(psql.stdout, "data");
  return () => {
    psql.stdin.end("COMMIT;\n");
  };
}

/**
 * The milliseconds from a completion to a client's read of its event; or,
 * `behindTransaction`, from the end of a transaction that has held the log
 * since before the completion, and for 5 s after it.
 */
async function followEvents(
  delivery: Delivery,
  candidate: string,
  behindTransaction: boolean,
): Promise<number> {
  const { id, token } = await startAttempt(delivery, candidate);
  const path = await eventsPath(delivery.credential);
  const complete = () =>
    send(token, "POST", `/v1/attempts/${id}/end`, undefined, "kernel-2");
  const milliseconds = await delay(
    async () => {
      const { data } = await send(delivery.credential, "GET", path);
      const [event] = data as { type: string }[];
      if (event?.type !== "attempt.completed") {
        throw new Error("the waiting read did not return the completion");
      }
    },
    behindTransaction
      ? async () => {
          const commit = await holdEventLog();
          await complete();
          await sleep(5000);
          commit();
        }
      : complete,
  );
  if (behindTransaction && milliseconds < 0) {
    throw new Error("the read was answered while the transaction was open");
  }
  return milliseconds;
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
          followEvents(delivery, candidate, false),
        ),
        1000,
      ),
      answered(
        "`kernel/performance#Event behind an open transaction`",
        await times(held, "held", (candidate) =>
          followEvents(delivery, candidate, true),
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
    const attempts = await startAttempts(delivery, short ? 100 : 10_000);
    const candidates = await holdWaiting(
      "`kernel/performance#Ten thousand waiting candidates`",
      "kernel-1",
      await forEachOf(attempts, async ({ id, token }) => ({
        path: await statePath(id, token),
        bearerToken: token,
      })),
    );
    const path = await eventsPath(delivery.credential);
    const clients = await holdWaiting(
      "`kernel/performance#A thousand clients following the event log`",
      "kernel-1",
      await forEachOf(Array.from({ length: short ? 50 : 1000 }), async () => ({
        path,
        bearerToken: await issueCredential(delivery.tenant, ["events:read"]),
      })),
    );
    return [candidates, clients];
  },
};
