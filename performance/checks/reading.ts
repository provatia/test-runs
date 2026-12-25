/**
 * One organisation reads the results of its examination without a pause,
 * while the candidates of another save their responses, and a third reads
 * its results now and then.
 */
import { setTimeout as sleep } from "node:timers/promises";

import { testStaffSession } from "@provatia/platform-testing/staff-session";

import type { Reads } from "../k6/script-input.ts";
import type { Check } from "../lib/check.ts";
import { ADDRESSES, standing } from "../lib/environment.ts";
import { counted, drive, type Metrics, runK6, valueOf } from "../lib/k6.ts";
import { prepareDelivery, TEST_ITEMS } from "../lib/kernel.ts";
import { completeAttempts, publishExamination } from "../lib/platform.ts";

/** How long after one is answered the third organisation reads again. */
const PAUSE_MILLISECONDS = 1000;

/**
 * The path of the results of an examination of `count` completed attempts,
 * of an organisation of its own, as whose staff the tests then sign in.
 */
async function completedResults(count: number): Promise<string> {
  const { id, entries } = await publishExamination(count, {
    admitted_by: "automatic",
  });
  await completeAttempts(entries);
  return `/v1/examinations/${id}/results`;
}

/**
 * Reads the list at `path` with the staff session `cookie` for `seconds`:
 * how many were answered and how many were not, and the longest answer, in
 * milliseconds.
 */
async function readNowAndThen(
  path: string,
  cookie: string,
  seconds: number,
): Promise<{ answered: number; failed: number; longest: number }> {
  const read = { answered: 0, failed: 0, longest: 0 };
  const until = Date.now() + seconds * 1000;
  while (Date.now() < until) {
    const sent = performance.now();
    const isAnswered = await fetch(`${ADDRESSES.platform}${path}`, {
      headers: { cookie },
    }).then(
      async (answer) => {
        await answer.arrayBuffer();
        return answer.ok;
      },
      () => false,
    );
    read[isAnswered ? "answered" : "failed"] += 1;
    read.longest = Math.max(read.longest, performance.now() - sent);
    await sleep(PAUSE_MILLISECONDS);
  }
  return read;
}

export const reading: Check = {
  environment: "platform",
  async measure(short) {
    // As many reads as the proxy lets one address have in progress.
    const [attempts, atOnce, seconds] = short ? [3, 20, 5] : [1000, 2000, 300];
    const resultsOfThird = await completedResults(3);
    const cookieOfThird = testStaffSession();
    const results = await completedResults(attempts);
    const reads: Reads = {
      cookie: testStaffSession(),
      paths: Array.from({ length: atOnce }, (_, index) =>
        index % 2 === 0 ? results : `${results}/export`,
      ),
      seconds,
    };
    // Of a tenant of its own, another than that of the examination.
    const delivery = await prepareDelivery({ items: TEST_ITEMS });
    let readings:
      | Promise<[Metrics, Awaited<ReturnType<typeof readNowAndThen>>]>
      | undefined;
    const saves = await drive("save", delivery, seconds, ["kernel-1"], () => {
      readings = Promise.all([
        runK6("reading.ts", reads, seconds),
        readNowAndThen(resultsOfThird, cookieOfThird, seconds),
      ]);
    });
    if (readings === undefined) {
      throw new Error("no response was saved");
    }
    const [metrics, third] = await readings;
    const platform = await standing("platform");
    const made = valueOf(metrics, "http_reqs", "count");
    const failed = valueOf(metrics, "http_req_failed", "passes");
    return [
      {
        of: "`platform/performance#Lists and exports without a pause`",
        measured: `saves: ${saves.measured}; beside them, ${counted(atOnce, "requests")} at once made ${counted(made, "lists and exports")}, of which ${counted(failed, "failed")}`,
        // Reads that all fail are no load.
        met: saves.met && failed < made,
      },
      {
        of: "`platform/performance#A third organisation beside them`",
        measured: `${counted(third.answered, "lists")} of a third organisation answered, the slowest in ${third.longest.toFixed(0)} ms, and ${counted(third.failed, "lists")} not; the platform ${platform}`,
        met: third.failed === 0 && third.answered > 0 && platform === "running",
      },
    ];
  },
};
