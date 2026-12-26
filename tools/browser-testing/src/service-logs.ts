/**
 * What the services of a Playwright run log, kept in a file each while the
 * run goes on. A run that fails prints the last lines of each, and the
 * requests that may explain a page that waited, and keeps the files; a run
 * that passes removes them. A reporter does it, since it alone learns, after
 * the services have stopped, how the run ended.
 */
import { mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { FullResult, Reporter } from "@playwright/test/reporter";

import { LOG_DIRECTORY_VARIABLE } from "./services.ts";

/** As many as `scripts/test-with-kernel.sh` prints of the kernel's log. */
const LAST_LINES = 50;

/** The longest request that is not listed. */
const PROMPT_MILLISECONDS = 1000;

/** A service's record of a request, as `docs/operating.md` describes it. */
interface RequestRecord {
  readonly time: string;
  readonly method: string;
  readonly route: string | null;
  readonly status?: number;
  readonly error?: string;
  readonly duration_milliseconds: number;
}

/** The record of a request that `line` holds, if it holds one. */
function requestRecord(line: string): RequestRecord | undefined {
  try {
    const record = JSON.parse(line) as Partial<RequestRecord> | null;
    return typeof record?.duration_milliseconds === "number"
      ? (record as RequestRecord)
      : undefined;
  } catch {
    // A line that is no record, such as one a test service prints.
    return undefined;
  }
}

/**
 * The requests of `log` that took longer than a second or got no answer, the
 * longest of each route and outcome with the number of its like, since a
 * page's waiting requests are many and long.
 */
export function slowRequests(log: string): string[] {
  const alike = new Map<string, { count: number; longest: RequestRecord }>();
  for (const line of log.split("\n")) {
    const record = requestRecord(line);
    if (
      record === undefined ||
      (record.error === undefined &&
        record.duration_milliseconds <= PROMPT_MILLISECONDS)
    ) {
      continue;
    }
    const outcome = record.error ?? String(record.status);
    const key = `${record.method} ${record.route ?? "no endpoint"}: ${outcome}`;
    const seen = alike.get(key);
    alike.set(key, {
      count: (seen?.count ?? 0) + 1,
      longest:
        seen !== undefined &&
        seen.longest.duration_milliseconds >= record.duration_milliseconds
          ? seen.longest
          : record,
    });
  }
  return [...alike].map(
    ([key, { count, longest }]) =>
      `${count} × ${key}, the longest ${Math.round(longest.duration_milliseconds)} ms, logged at ${longest.time}`,
  );
}

/** The reporter of a run whose setup starts services. */
export default class ServiceLogs implements Reporter {
  readonly #directory = mkdtempSync(join(tmpdir(), "provatia-service-logs-"));

  constructor() {
    process.env[LOG_DIRECTORY_VARIABLE] = this.#directory;
  }

  onEnd(result: FullResult): void {
    const files = readdirSync(this.#directory);
    if (result.status === "passed" || files.length === 0) {
      rmSync(this.#directory, { recursive: true });
      return;
    }
    for (const file of files) {
      const path = join(this.#directory, file);
      const log = readFileSync(path, "utf8");
      const slow = slowRequests(log);
      console.error(
        [
          "",
          `the last lines of ${path}:`,
          ...log.trimEnd().split("\n").slice(-LAST_LINES),
          "",
          `its requests that took longer than ${PROMPT_MILLISECONDS} ms or got no answer: ${slow.length === 0 ? "none" : ""}`,
          ...slow,
        ].join("\n"),
      );
    }
  }

  printsToStdio(): boolean {
    return false;
  }
}
