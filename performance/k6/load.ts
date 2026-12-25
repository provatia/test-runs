/**
 * Drives one operation of a candidate at a constant rate, from the first
 * second, and holds it to its budget: no request fails, none is left out
 * because the rate was not sustained, and the 99th percentile is within the
 * latency. Each virtual user has an attempt of its own, so its operations
 * never conflict. Requests that prepare an operation, tagged `setup`, count
 * towards failures only.
 */
import exec from "k6/execution";
import http, { type RefinedResponse, type ResponseType } from "k6/http";

import { BUDGETS, type Operation } from "./budgets.ts";
import {
  ADDRESSES,
  INPUT,
  type Load,
  SETUP_TIMEOUT_SECONDS,
  STARTED,
} from "./script-input.ts";

export { handleSummary } from "./summary.ts";

/** k6's console, which `@types/k6` does not declare. */
declare const console: { log(message: string): void };

const LOAD = JSON.parse(open(INPUT)) as Load;

/** The virtual users, enough while an operation takes less than a second. */
const USERS = LOAD.rate;

/** The requests `setup` sends at once. */
const BATCH = 100;

/** An attempt at an item, as its candidate's browser follows it. */
interface Attempt {
  readonly id: string;
  readonly token: string;
  item: string;
  revision: number;
}

type Response = RefinedResponse<ResponseType | undefined>;

/** The virtual user's attempt, once it has one. */
let own: Attempt | undefined;

/** The attempts this virtual user has started, and its saves. */
let started = 0;
let saves = 0;

/** The address of the instance that user `index`, from 0, sends to. */
function address(index: number): string {
  const instance = LOAD.instances[index % LOAD.instances.length];
  if (instance === undefined) {
    throw new Error("the load names no instance");
  }
  return ADDRESSES[instance];
}

/** The parameters of a request with `token`, counted towards `operation`. */
function params(token: string, operation: Operation | "setup") {
  return {
    headers: {
      Authorization: `Bearer ${token}`,
      "Content-Type": "application/json",
    },
    // The name stands for the URL, whose identifiers would make a series of
    // metrics of each attempt.
    tags: { operation, name: operation },
    timeout: "10s",
  };
}

/** The JSON body of `response`, which must be a success. */
function body(response: Response): Record<string, unknown> {
  if (response.status < 200 || response.status >= 300) {
    throw new Error(
      `${response.url} answered ${String(response.status)}: ${typeof response.body === "string" ? response.body : ""}`,
    );
  }
  return response.json() as Record<string, unknown>;
}

/** The answer to a request of the virtual user. */
function send(
  method: "GET" | "POST",
  path: string,
  token: string,
  operation: Operation | "setup",
  sent?: unknown,
): Record<string, unknown> {
  return body(
    http.request(
      method,
      `${address(exec.vu.idInTest - 1)}${path}`,
      sent === undefined ? null : JSON.stringify(sent),
      params(token, operation),
    ),
  );
}

/** The attempt that `answer` says was started, its item still to be read. */
function attemptOf(answer: Record<string, unknown>): Attempt {
  return {
    id: (answer["attempt"] as { id: string }).id,
    token: (answer["candidate_session_token"] as { token: string }).token,
    item: "",
    revision: 0,
  };
}

/** Places `attempt` at the item that `view` shows. */
function place(attempt: Attempt, view: Record<string, unknown>): void {
  attempt.item = view["item"] as string;
  attempt.revision = view["revision"] as number;
}

/** Starts an attempt for a candidate of its own, as `operation`. */
function startAttempt(operation: "start" | "setup"): Attempt {
  started += 1;
  return attemptOf(
    send(
      "POST",
      `/v1/deliveries/${LOAD.delivery}/attempts`,
      LOAD.credential,
      operation,
      {
        candidate: `${LOAD.operation}-${String(exec.vu.idInTest)}-${String(started)}`,
      },
    ),
  );
}

/** The virtual user's attempt, at first its own of `attempts`. */
function ownAttempt(attempts: readonly Attempt[]): Attempt {
  own ??= attempts[exec.vu.idInTest - 1];
  if (own === undefined) {
    throw new Error("the virtual user has no attempt");
  }
  return own;
}

/** Logs `STARTED` once, as the first operation starts. */
function announce(): void {
  if (exec.scenario.iterationInTest === 0) {
    console.log(STARTED);
  }
}

export const options = {
  setupTimeout: `${String(SETUP_TIMEOUT_SECONDS)}s`,
  batch: BATCH,
  batchPerHost: BATCH,
  scenarios: {
    load: {
      executor: "constant-arrival-rate",
      rate: LOAD.rate,
      timeUnit: "1s",
      duration: `${String(LOAD.seconds)}s`,
      preAllocatedVUs: USERS,
      exec: LOAD.operation,
    },
  },
  thresholds: {
    http_req_failed: ["rate==0"],
    [`http_req_duration{operation:${LOAD.operation}}`]: [
      `p(99)<=${String(BUDGETS[LOAD.operation].latencyMilliseconds)}`,
    ],
    [`http_reqs{operation:${LOAD.operation}}`]: ["count>0"],
    dropped_iterations: ["count==0"],
  },
  summaryTrendStats: ["med", "p(99)"],
};

/** An attempt at its first item for each virtual user that needs one. */
export function setup(): readonly Attempt[] {
  const attempts: Attempt[] = [];
  if (LOAD.operation === "start" || LOAD.operation === "complete") {
    return attempts;
  }
  for (let first = 0; first < USERS; first += BATCH) {
    const users = Array.from(
      { length: Math.min(BATCH, USERS - first) },
      (_, index) => first + index,
    );
    const answers = http.batch(
      users.map((user) => ({
        method: "POST",
        url: `${address(user)}/v1/deliveries/${LOAD.delivery}/attempts`,
        body: JSON.stringify({ candidate: `user-${String(user)}` }),
        params: params(LOAD.credential, "setup"),
      })),
    );
    const batch = answers.map((answer) => attemptOf(body(answer)));
    const views = http.batch(
      batch.map(({ id, token }, index) => ({
        method: "GET",
        url: `${address(first + index)}/v1/attempts/${id}/item`,
        params: params(token, "setup"),
      })),
    );
    batch.forEach((attempt, index) => {
      place(attempt, body(views[index] as Response));
    });
    attempts.push(...batch);
  }
  return attempts;
}

/** Starts an attempt for a new candidate. */
export function start(): void {
  announce();
  startAttempt("start");
}

/** Retrieves the current item. */
export function retrieve(attempts: readonly Attempt[]): void {
  announce();
  const { id, token } = ownAttempt(attempts);
  send("GET", `/v1/attempts/${id}/item`, token, "retrieve");
}

/** Saves another choice than the save before. */
export function save(attempts: readonly Attempt[]): void {
  announce();
  const attempt = ownAttempt(attempts);
  saves += 1;
  const saved = send(
    "POST",
    `/v1/attempts/${attempt.id}/items/${attempt.item}/responses`,
    attempt.token,
    "save",
    {
      save: `save-${String(saves)}`,
      revision: attempt.revision,
      responses: {
        RESPONSE: {
          base: { identifier: saves % 2 === 0 ? "ChoiceA" : "ChoiceB" },
        },
      },
    },
  );
  attempt.revision = saved["revision"] as number;
}

/** Moves `attempt` to the `to` item, as `operation`. */
function move(
  attempt: Attempt,
  to: "next" | "previous",
  operation: "navigate" | "setup",
): void {
  saves += 1;
  place(
    attempt,
    send("POST", `/v1/attempts/${attempt.id}/moves`, attempt.token, operation, {
      save: `move-${String(saves)}`,
      from: attempt.item,
      move: to,
    }),
  );
}

/** Moves between the first item and the second. */
export function navigate(attempts: readonly Attempt[]): void {
  announce();
  move(
    ownAttempt(attempts),
    ownAttempt(attempts).item === "I1" ? "next" : "previous",
    "navigate",
  );
}

/** Submits the current item, and moves on, or starts another attempt after the last. */
export function submit(attempts: readonly Attempt[]): void {
  announce();
  const attempt = ownAttempt(attempts);
  send(
    "POST",
    `/v1/attempts/${attempt.id}/items/${attempt.item}/submission`,
    attempt.token,
    "submit",
    { revision: attempt.revision },
  );
  if (attempt.item !== `I${String(LOAD.items)}`) {
    move(attempt, "next", "setup");
    return;
  }
  own = startAttempt("setup");
  place(own, send("GET", `/v1/attempts/${own.id}/item`, own.token, "setup"));
}

/** Starts an attempt, and ends it. */
export function complete(): void {
  announce();
  const { id, token } = startAttempt("setup");
  send("POST", `/v1/attempts/${id}/end`, token, "complete");
}
