/**
 * The calls the first test module of the portable custom interactions,
 * `content/portable/modules/api.js`, reports, read in the page through the
 * commands of `api-report-commands.ts`. A report reaches the test after the
 * page has moved on, so a test waits for the one it expects.
 */
import { MAX_WAIT_MILLISECONDS } from "@provatia/kernel-testing/waits";
import { vi } from "vitest";
import { commands } from "vitest/browser";

/** A call the module reports, with what it was given. */
export interface Report {
  readonly method: string;
  readonly received?: Readonly<Record<string, unknown>>;
  readonly properties?: unknown;
}

/** How many calls the module has reported so far. */
export async function reportCount(): Promise<number> {
  return (await commands.apiReports()).length;
}

/**
 * The calls the module reports after the first `count`, once it has
 * reported `method` among them; rejects when it has not within the wait of
 * `@provatia/kernel-testing/waits`.
 */
export function reportsUntil(count: number, method: string): Promise<Report[]> {
  return vi.waitFor(
    async () => {
      const reports = ((await commands.apiReports()) as Report[]).slice(count);
      if (!reports.some((report) => report.method === method)) {
        throw new Error(`the module reported no call of ${method}`);
      }
      return reports;
    },
    { timeout: MAX_WAIT_MILLISECONDS },
  );
}
