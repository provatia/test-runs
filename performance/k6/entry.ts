/**
 * Enters each access code of the input at the rate of the entry budget, from
 * the first second.
 */
import exec from "k6/execution";
import http from "k6/http";

import { ENTRY } from "./budgets.ts";
import { ADDRESSES, INPUT } from "./script-input.ts";

export { handleSummary } from "./summary.ts";

const ACCESS_CODES = JSON.parse(open(INPUT)) as readonly string[];

export const options = {
  scenarios: {
    entry: {
      executor: "constant-arrival-rate",
      rate: ENTRY.rate,
      timeUnit: "1s",
      duration: `${String(ACCESS_CODES.length / ENTRY.rate)}s`,
      // An entry takes far less than a second.
      preAllocatedVUs: ENTRY.rate,
    },
  },
  thresholds: {
    http_req_failed: ["rate==0"],
    "http_req_duration{operation:entry}": [
      `p(99)<=${String(ENTRY.latencyMilliseconds)}`,
    ],
    "http_reqs{operation:entry}": [`count==${String(ACCESS_CODES.length)}`],
    dropped_iterations: ["count==0"],
  },
  summaryTrendStats: ["med", "p(99)"],
};

export default function (): void {
  const accessCode = ACCESS_CODES[exec.scenario.iterationInTest];
  // k6 starts one more iteration as the duration ends.
  if (accessCode === undefined) {
    return;
  }
  http.post(
    `${ADDRESSES.platform}/v1/entry`,
    JSON.stringify({ access_code: accessCode }),
    {
      headers: { "Content-Type": "application/json" },
      tags: { operation: "entry" },
      timeout: "10s",
    },
  );
}
