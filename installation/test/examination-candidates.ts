/**
 * The candidates of an examination of the assessment platform, around a
 * backup of the installation. Run as
 * `node installation/test/examination-candidates.ts <platform's public URL> start|finish`,
 * with the access code of each on a line of the standard input. With `start`
 * they enter and start one after another, a line printed for each, until
 * SIGTERM, before which they must not run out. With `finish` each enters,
 * goes on with the attempt they started, or starts one, answers, and ends it.
 */
import assert from "node:assert/strict";
import { text } from "node:stream/consumers";
import { setTimeout } from "node:timers/promises";

import {
  answerAndEnd,
  enter,
  ESSAY,
  start,
} from "../../tools/platform-testing/src/candidates.ts";
import { forEachOf } from "../../tools/platform-testing/src/examinations.ts";

const MILLISECONDS_BETWEEN_STARTS = 50;

const [platform = "", act = ""] = process.argv.slice(2);
assert(
  platform && ["start", "finish"].includes(act),
  "the platform's URL, and start or finish, are needed",
);
const accessCodes = (await text(process.stdin)).trim().split("\n");

if (act === "finish") {
  await forEachOf(accessCodes, async (accessCode) => {
    await answerAndEnd(platform, await enter(platform, accessCode), ESSAY);
  });
  console.log(`${String(accessCodes.length)} candidates ended their attempt`);
} else {
  const stop = new AbortController();
  process.once("SIGTERM", () => {
    stop.abort();
  });
  let started = 0;
  for (const accessCode of accessCodes) {
    if (stop.signal.aborted) break;
    await start(platform, await enter(platform, accessCode));
    started += 1;
    console.log(`${String(started)} candidates have started`);
    await setTimeout(MILLISECONDS_BETWEEN_STARTS);
  }
  assert(
    stop.signal.aborted,
    "every candidate had started before the backup ended",
  );
}
