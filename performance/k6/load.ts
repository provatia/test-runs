/**
 * Drives one operation of a candidate at a constant rate, from the first
 * second, and holds it to its budget: no request fails, none is left out
 * because the rate was not sustained, and the 99th percentile is within the
 * latency. Each virtual user has an attempt of its own, so its operations
 * never conflict. Requests that prepare an operation, tagged `setup`, count
 * towards failures only.
 */
import type {
  ItemView,
  MoveCandidate,
  ResponseId,
  SavedResponses,
  SaveId,
  SaveResponses,
  SubmitItem,
} from "@provatia/kernel-client";
import { SharedArray } from "k6/data";
import exec from "k6/execution";
import http from "k6/http";

import { BUDGETS, type Operation } from "./budgets.ts";
import { ADDRESSES, type Attempt, INPUT, type Load } from "./script-input.ts";

export { handleSummary } from "./summary.ts";

const read = () => JSON.parse(open(INPUT)) as Load;

/** The load without its attempts, of which each virtual user copies only its own. */
const LOAD = new SharedArray("load", () => [
  { ...read(), attempts: [] },
])[0] as Load;
const ATTEMPTS = new SharedArray("attempts", () => [...read().attempts]);

const RESPONSE = "RESPONSE" as ResponseId;

/** The virtual user's attempt, once it has one. */
let own: Attempt | undefined;

/** The attempts this virtual user has started, and the changes it has sent. */
let started = 0;
let changes = 0;

/** The identifier of the virtual user's next change. */
function nextSave(): SaveId {
  changes += 1;
  return `change-${String(changes)}` as SaveId;
}

/** The answer to a request of the virtual user, which must be a success. */
function send(
  method: "GET" | "POST",
  path: string,
  token: string,
  operation: Operation | "setup",
  sent?: unknown,
): unknown {
  const instance = LOAD.instances[exec.vu.idInTest % LOAD.instances.length];
  if (instance === undefined) {
    throw new Error("the load names no instance");
  }
  const response = http.request(
    method,
    `${ADDRESSES[instance]}${path}`,
    sent === undefined ? null : JSON.stringify(sent),
    {
      headers: {
        Authorization: `Bearer ${token}`,
        "Content-Type": "application/json",
      },
      // The name stands for the URL, whose identifiers would make a series of
      // metrics of each attempt.
      tags: { operation, name: operation },
      timeout: "10s",
    },
  );
  if (response.status < 200 || response.status >= 300) {
    throw new Error(
      `${response.url} answered ${String(response.status)}: ${typeof response.body === "string" ? response.body : ""}`,
    );
  }
  return response.json();
}

/** Starts an attempt for a candidate of its own, as `operation`. */
function startAttempt(
  operation: "start" | "setup",
): Pick<Attempt, "id" | "token"> {
  started += 1;
  const answer = send(
    "POST",
    `/v1/deliveries/${LOAD.delivery}/attempts`,
    LOAD.credential,
    operation,
    {
      candidate: `${LOAD.operation}-${String(exec.vu.idInTest)}-${String(started)}`,
    },
  ) as {
    readonly attempt: { readonly id: string };
    readonly candidate_session_token: { readonly token: string };
  };
  return {
    id: answer.attempt.id,
    token: answer.candidate_session_token.token,
  };
}

/** The virtual user's attempt, at first its own of the load. */
function ownAttempt(): Attempt {
  own ??= ATTEMPTS[exec.vu.idInTest - 1];
  if (own === undefined) {
    throw new Error("the virtual user has no attempt");
  }
  return own;
}

export const options = {
  scenarios: {
    load: {
      executor: "constant-arrival-rate",
      rate: LOAD.rate,
      timeUnit: "1s",
      duration: `${String(LOAD.seconds)}s`,
      // Enough while an operation takes less than a second.
      preAllocatedVUs: LOAD.rate,
      exec: LOAD.operation,
    },
  },
  thresholds: {
    http_req_failed: ["rate==0"],
    [`http_req_failed{operation:${LOAD.operation}}`]: ["rate==0"],
    [`http_req_duration{operation:${LOAD.operation}}`]: [
      `p(99)<=${String(BUDGETS[LOAD.operation].latencyMilliseconds)}`,
    ],
    [`http_reqs{operation:${LOAD.operation}}`]: ["count>0"],
    dropped_iterations: ["count==0"],
  },
  summaryTrendStats: ["med", "p(99)"],
};

/** Starts an attempt for a new candidate. */
export function start(): void {
  startAttempt("start");
}

/** Retrieves the current item. */
export function retrieve(): void {
  const { id, token } = ownAttempt();
  send("GET", `/v1/attempts/${id}/item`, token, "retrieve");
}

/** Saves another choice than the save before. */
export function save(): void {
  const attempt = ownAttempt();
  const { revision } = send(
    "POST",
    `/v1/attempts/${attempt.id}/items/${attempt.item}/responses`,
    attempt.token,
    "save",
    {
      save: nextSave(),
      revision: attempt.revision,
      responses: {
        [RESPONSE]: {
          base: { identifier: changes % 2 === 0 ? "ChoiceA" : "ChoiceB" },
        },
      },
    } satisfies SaveResponses,
  ) as SavedResponses;
  own = { ...attempt, revision };
}

/** Moves `attempt` to the `to` item, as `operation`. */
function move(
  attempt: Attempt,
  to: "next" | "previous",
  operation: "navigate" | "setup",
): void {
  const { item, revision } = send(
    "POST",
    `/v1/attempts/${attempt.id}/moves`,
    attempt.token,
    operation,
    {
      save: nextSave(),
      from: attempt.item,
      move: to,
    } satisfies MoveCandidate,
  ) as ItemView;
  own = { ...attempt, item, revision };
}

/** Moves between the first item and the second. */
export function navigate(): void {
  const attempt = ownAttempt();
  move(attempt, attempt.item === "I1" ? "next" : "previous", "navigate");
}

/** Submits the current item, and moves on, or starts another attempt after the last. */
export function submit(): void {
  const attempt = ownAttempt();
  send(
    "POST",
    `/v1/attempts/${attempt.id}/items/${attempt.item}/submission`,
    attempt.token,
    "submit",
    { save: nextSave(), revision: attempt.revision } satisfies SubmitItem,
  );
  if (attempt.item !== `I${String(LOAD.items)}`) {
    move(attempt, "next", "setup");
    return;
  }
  const next = startAttempt("setup");
  const { item, revision } = send(
    "GET",
    `/v1/attempts/${next.id}/item`,
    next.token,
    "setup",
  ) as ItemView;
  own = { ...next, item, revision };
}

/** Starts an attempt, and ends it. */
export function complete(): void {
  const { id, token } = startAttempt("setup");
  send("POST", `/v1/attempts/${id}/end`, token, "complete");
}
