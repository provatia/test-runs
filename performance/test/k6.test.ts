import { expect, test } from "vitest";

import { describe as inWords, met, metricsOf } from "../lib/k6.ts";

/** The metrics of a run of saves whose 99th percentile was held or not. */
function metrics(ok: boolean) {
  return {
    "http_reqs{operation:save}": { values: { count: 150_001 } },
    dropped_iterations: { values: { count: 2 } },
    http_req_failed: { values: { passes: 1, fails: 150_500 } },
    "http_req_duration{operation:save}": {
      values: { med: 1.39, "p(99)": 2.491 },
      thresholds: { "p(99)<=30": { ok } },
    },
  };
}

test("a run is told by its requests, what was lost, and its latencies", () => {
  expect(inWords(metrics(true), "save")).toBe(
    "150,001 requests, 2 dropped and 1 failed, median 1.39 ms, 99th percentile 2.49 ms",
  );
});

test("one threshold crossed misses the budget", () => {
  expect(met(metrics(true))).toBe(true);
  expect(met(metrics(false))).toBe(false);
});

test("a load that the services refuse is no measurement", () => {
  const failed = (rate: number) =>
    JSON.stringify({
      http_req_failed: { values: { rate: rate / 2 } },
      "http_req_failed{operation:submit}": { values: { rate } },
    });
  expect(() => metricsOf("load.ts", failed(1))).toThrow(
    "every request of load.ts failed",
  );
  expect(metricsOf("load.ts", failed(0.99))).toEqual(JSON.parse(failed(0.99)));
  expect(() => metricsOf("load.ts", "")).toThrow(
    "load.ts ended without its summary",
  );
});
