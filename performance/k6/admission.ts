/**
 * Admits a room of waiting entries at once: one virtual user holds each
 * candidate's waiting request, the invigilator admits every waiting entry
 * `ADMIT_AFTER_SECONDS` later, and the candidates, shown the start page, then
 * press Start one after another over `STARTS_SECONDS`, each of which answers
 * with a candidate session token, and read the attempt's item with it. When
 * the room has an end, each candidate then follows the attempt's state, as the
 * player does, until the end completes it; when the invigilator closes the
 * room at that end, each then holds a waiting request for the entry, as the
 * end page does, until it reads that the attempt ended with the examination.
 */
import type { AttemptAccess, CandidateEntry } from "@provatia/platform-client";
import exec from "k6/execution";
import http from "k6/http";
import { Counter, Trend } from "k6/metrics";
import { setTimeout } from "k6/timers";

import {
  MAX_ADMISSION_SECONDS,
  MAX_END_SECONDS,
  MAX_START_SECONDS,
  STARTS_SECONDS,
} from "./budgets.ts";
import { ADDRESSES, INPUT, type Room } from "./script-input.ts";

export { handleSummary } from "./summary.ts";

const ROOM = JSON.parse(open(INPUT)) as Room;
const CANDIDATES = ROOM.entryTokens.length;

/** Long enough for a batch of 1,000 requests to be sent before the admission. */
const ADMIT_AFTER_SECONDS = 10;

/**
 * The least time a waiting request is held: only the admission answers one,
 * so one held this long was open before it.
 */
const MIN_HELD_SECONDS = 5;

const WAIT_SECONDS = 55;

/**
 * The time from the admission's scheduled start, which is no later than its
 * request, to the last candidate's start page.
 */
const ROOM_ADMITTED = new Trend("room_admitted", true);
const ENTRIES_ADMITTED = new Counter("entries_admitted");
const TOKENS_ACCEPTED = new Counter("tokens_accepted");

/** The time from the room's end to the last candidate's completed attempt. */
const ROOM_ENDED = new Trend("room_ended", true);
const ATTEMPTS_ENDED = new Counter("attempts_ended");

/** The time from the close to the last end page that read of it. */
const ROOM_CLOSED = new Trend("room_closed", true);
const PAGES_CLOSED = new Counter("pages_closed");

/** How long the run may last, with the end and its bound when it has one. */
const MAX_DURATION =
  ROOM.endsAt === undefined
    ? "2m"
    : `${String(
        Math.ceil((Date.parse(ROOM.endsAt) - Date.now()) / 1000) +
          MAX_END_SECONDS +
          WAIT_SECONDS,
      )}s`;

export const options = {
  scenarios: {
    candidates: {
      executor: "shared-iterations",
      exec: "candidates",
      maxDuration: MAX_DURATION,
    },
    invigilator: {
      executor: "shared-iterations",
      exec: "invigilator",
      startTime: `${String(ADMIT_AFTER_SECONDS)}s`,
      maxDuration: "2m",
    },
    ...(ROOM.closed === true && ROOM.endsAt !== undefined
      ? {
          closing: {
            executor: "shared-iterations",
            exec: "close",
            startTime: `${String(Math.ceil((Date.parse(ROOM.endsAt) - Date.now()) / 1000))}s`,
            maxDuration: "2m",
          },
        }
      : {}),
  },
  batch: CANDIDATES,
  batchPerHost: CANDIDATES,
  thresholds: {
    http_req_failed: ["rate==0"],
    "http_req_duration{operation:wait}": [
      `min>=${String(MIN_HELD_SECONDS * 1000)}`,
    ],
    "http_req_duration{operation:start}": [
      `max<=${String(MAX_START_SECONDS * 1000)}`,
    ],
    "http_reqs{operation:start}": [`count==${String(CANDIDATES)}`],
    entries_admitted: [`count==${String(CANDIDATES)}`],
    tokens_accepted: [`count==${String(CANDIDATES)}`],
    room_admitted: [`max<=${String(MAX_ADMISSION_SECONDS * 1000)}`],
    ...(ROOM.endsAt === undefined
      ? {}
      : {
          attempts_ended: [`count==${String(CANDIDATES)}`],
          room_ended: [`max<=${String(MAX_END_SECONDS * 1000)}`],
        }),
    ...(ROOM.closed === true
      ? {
          pages_closed: [`count==${String(CANDIDATES)}`],
          room_closed: [`max<=${String(MAX_END_SECONDS * 1000)}`],
        }
      : {}),
  },
  summaryTrendStats: ["min", "max"],
};

/** The parameters of a candidate's request, counted towards `operation`. */
function params(token: string, operation: string) {
  return {
    headers: { Authorization: `Bearer ${token}` },
    tags: { operation },
    timeout: `${String(WAIT_SECONDS + 30)}s`,
  };
}

/**
 * Holds the waiting request of each attempt for its state, from the version
 * its item read, until the attempt is completed or the bound after `endsAt`
 * has passed.
 */
function follow(
  attempts: readonly {
    readonly access: AttemptAccess;
    readonly version: number;
  }[],
  endsAt: number,
): void {
  let open = attempts;
  while (open.length > 0 && Date.now() - endsAt < MAX_END_SECONDS * 1000) {
    const states = http.batch(
      open.map(({ access, version }) => ({
        method: "GET",
        url: `${access.kernel_url.replace(/\/$/, "")}/v1/attempts/${access.attempt}/state?seen=${String(version)}&wait=${String(WAIT_SECONDS)}`,
        params: params(access.candidate_session_token, "state"),
      })),
    );
    const read = open.map(({ access }, index) => ({
      access,
      state: states[index]?.json() as { state: string; version: number },
    }));
    const ended = read.filter(({ state }) => state.state === "completed");
    ATTEMPTS_ENDED.add(ended.length);
    if (ended.length > 0) {
      ROOM_ENDED.add(Date.now() - endsAt);
    }
    open = read
      .filter(({ state }) => state.state !== "completed")
      .map(({ access, state }) => ({ access, version: state.version }));
  }
}

/**
 * Holds a waiting request for the entry of each of `entryTokens`, until it
 * reads that the attempt ended with the examination or the bound after
 * `closedAt` has passed.
 */
function awaitEnd(entryTokens: readonly string[], closedAt: number): void {
  let open = entryTokens;
  while (open.length > 0 && Date.now() - closedAt < MAX_END_SECONDS * 1000) {
    const waits = http.batch(
      open.map((token) => ({
        method: "GET",
        url: `${ADDRESSES.platform}/v1/entry?seen=admitted&wait=${String(WAIT_SECONDS)}`,
        params: params(token, "entry"),
      })),
    );
    const left = open.filter((_, index) => {
      const wait = waits[index];
      return (
        wait?.status !== 200 ||
        (wait.json() as Pick<CandidateEntry, "attempt_end">).attempt_end !==
          "delivery_ended"
      );
    });
    if (left.length < open.length) {
      PAGES_CLOSED.add(open.length - left.length);
      ROOM_CLOSED.add(Date.now() - closedAt);
    }
    open = left;
  }
}

/** The answer to the start of each of `ROOM`'s candidates, in their order. */
function starts() {
  return Promise.all(
    ROOM.entryTokens.map(async (token, index) => {
      await new Promise<void>((resolve) => {
        setTimeout(resolve, (index * STARTS_SECONDS * 1000) / CANDIDATES);
      });
      return http.asyncRequest(
        "POST",
        `${ADDRESSES.platform}/v1/entry/attempts`,
        null,
        params(token, "start"),
      );
    }),
  );
}

export async function candidates(): Promise<void> {
  const admission = exec.scenario.startTime + ADMIT_AFTER_SECONDS * 1000;
  const waits = http.batch(
    ROOM.entryTokens.map((token) => ({
      method: "GET",
      url: `${ADDRESSES.platform}/v1/entry?seen=waiting&wait=${String(WAIT_SECONDS)}`,
      params: params(token, "wait"),
    })),
  );
  ENTRIES_ADMITTED.add(
    waits.filter(
      (wait) =>
        wait.status === 200 &&
        (wait.json() as Pick<CandidateEntry, "state">).state === "admitted",
    ).length,
  );
  ROOM_ADMITTED.add(Date.now() - admission);
  const accesses = await starts();
  const taken = accesses
    .filter((access) => access.status === 200)
    .map((access) => access.json() as AttemptAccess);
  const items = http.batch(
    taken.map(({ kernel_url, attempt, candidate_session_token }) => ({
      method: "GET",
      url: `${kernel_url.replace(/\/$/, "")}/v1/attempts/${attempt}/item`,
      params: params(candidate_session_token, "item"),
    })),
  );
  TOKENS_ACCEPTED.add(items.filter((item) => item.status === 200).length);
  if (ROOM.endsAt !== undefined) {
    follow(
      taken.flatMap((access, index) => {
        const item = items[index];
        return item?.status === 200
          ? [{ access, version: (item.json() as { version: number }).version }]
          : [];
      }),
      Date.parse(ROOM.endsAt),
    );
    if (ROOM.closed === true) {
      awaitEnd(
        ROOM.entryTokens.filter((_, index) => accesses[index]?.status === 200),
        Date.parse(ROOM.endsAt),
      );
    }
  }
}

export function invigilator(): void {
  http.post(
    `${ADDRESSES.platform}/v1/examinations/${ROOM.examination}/admission`,
    null,
    { headers: { Cookie: ROOM.cookie, Origin: ROOM.origin } },
  );
}

export function close(): void {
  http.post(
    `${ADDRESSES.platform}/v1/examinations/${ROOM.examination}/close`,
    null,
    { headers: { Cookie: ROOM.cookie, Origin: ROOM.origin } },
  );
}
