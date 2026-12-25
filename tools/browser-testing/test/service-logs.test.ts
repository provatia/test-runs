import { existsSync } from "node:fs";
import type { FullResult } from "@playwright/test/reporter";
import { afterEach, expect, test, vi } from "vitest";

import ServiceLogs, { slowRequests } from "../src/service-logs.ts";
import { keepLog, LOG_DIRECTORY_VARIABLE } from "../src/services.ts";

/** A line of a service's log that records a request to create an examination. */
function request(milliseconds: number, outcome: object): string {
  return JSON.stringify({
    time: `2026-01-01T00:00:00.${milliseconds}Z`,
    level: "info",
    message: "request",
    method: "POST",
    route: "/v1/examinations",
    ...outcome,
    duration_milliseconds: milliseconds,
  });
}

/** The result of a run that ended with `status`. */
function result(status: FullResult["status"]): FullResult {
  return { status, startTime: new Date(), duration: 1 };
}

afterEach(() => {
  vi.unstubAllEnvs();
  vi.restoreAllMocks();
});

test("the slow requests and those without an answer are listed, those alike once", () => {
  const log = [
    "issuer: http://127.0.0.1:7/",
    request(1000, { status: 201 }),
    request(1200, { status: 201 }),
    request(3400, { status: 201 }),
    request(2000, { status: 201 }),
    request(5, { error: "aborted" }),
    "",
  ].join("\n");
  expect(slowRequests(log)).toEqual([
    "3 × POST /v1/examinations: 201, the longest 3400 ms, logged at 2026-01-01T00:00:00.3400Z",
    "1 × POST /v1/examinations: aborted, the longest 5 ms, logged at 2026-01-01T00:00:00.5Z",
  ]);
});

test("a run that fails prints the last lines of each log and keeps it", () => {
  vi.stubEnv(LOG_DIRECTORY_VARIABLE, undefined);
  const printed = vi.spyOn(console, "error").mockReturnValue(undefined);
  const reporter = new ServiceLogs();
  keepLog("provatia-platform", "first\n");
  keepLog(
    "provatia-platform",
    "line\n".repeat(49) + request(1500, { status: 201 }) + "\n",
  );
  reporter.onEnd(result("failed"));
  const text = String(printed.mock.calls[0]?.[0]);
  expect(text).toContain("provatia-platform.log:\nline\n");
  expect(text).toContain("1 × POST /v1/examinations: 201, the longest 1500 ms");
  const directory = process.env[LOG_DIRECTORY_VARIABLE] ?? "";
  expect(existsSync(directory)).toBe(true);
  reporter.onEnd(result("passed"));
  expect(existsSync(directory)).toBe(false);
  expect(printed).toHaveBeenCalledTimes(1);
});
