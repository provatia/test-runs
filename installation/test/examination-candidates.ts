/**
 * The candidates of an examination of the assessment platform, around a
 * backup of the installation. Run as
 * `node installation/test/examination-candidates.ts <platform's public URL> start|finish`,
 * with the access code of each on a line of the standard input. With `start`
 * they enter and start one after another, a line printed for each, until
 * SIGTERM, before which they must not run out. The page of the first stays
 * open: it goes on after SIGTERM, and has to follow the attempt back to where
 * the backup has it; a line is printed for both. With `finish` each enters,
 * goes on with the attempt they started, or starts one, answers, and ends it.
 */
import assert from "node:assert/strict";
import { text } from "node:stream/consumers";
import { setTimeout } from "node:timers/promises";

import {
  AttemptController,
  memoryStore,
  type ResponseId,
  type Snapshot,
} from "../../packages/attempt-controller/dist/index.js";
import {
  answerAndEnd,
  enter,
  ESSAY,
  start,
} from "../../tools/platform-testing/src/candidates.ts";
import { forEachOf } from "../../tools/platform-testing/src/examinations.ts";

const MILLISECONDS_BETWEEN_STARTS = 50;
const RESPONSE = "RESPONSE" as ResponseId;

const [platform = "", act = ""] = process.argv.slice(2);
assert(
  platform && ["start", "finish"].includes(act),
  "the platform's URL, and start or finish, are needed",
);
const accessCodes = (await text(process.stdin)).trim().split("\n");

/** Resolves once `page` shows what `isReached` looks for. */
async function shown(
  page: AttemptController,
  isReached: (snapshot: Snapshot) => boolean,
): Promise<void> {
  while (!isReached(page.snapshot)) {
    await setTimeout(MILLISECONDS_BETWEEN_STARTS);
  }
}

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
  let page: AttemptController | undefined;
  for (const accessCode of accessCodes) {
    if (stop.signal.aborted) break;
    const access = await start(platform, await enter(platform, accessCode));
    page ??= await AttemptController.open(
      {
        baseUrl: String(access["kernel_url"]),
        candidateSessionToken: String(access["candidate_session_token"]),
      },
      { store: memoryStore() },
    );
    started += 1;
    console.log(`${String(started)} candidates have started`);
    await setTimeout(MILLISECONDS_BETWEEN_STARTS);
  }
  assert(
    stop.signal.aborted,
    "every candidate had started before the backup ended",
  );
  assert(page?.snapshot.item, "no page shows a question");
  const { item: atBackup } = page.snapshot.item;
  await page.navigate({ move: "next" });
  await page.navigate({ move: "next" });
  const { item: essay } = page.snapshot.item;
  page.respond(essay, RESPONSE, ESSAY.ESSAY);
  await shown(page, ({ saves }) => saves[RESPONSE] === "saved");
  await page.navigate({ move: "next" });
  console.log("the page has gone on");
  await shown(page, ({ item }) => item?.item === atBackup);
  await page.navigate({ move: "item", item: essay });
  assert.equal(page.snapshot.item.item, essay);
  assert.deepEqual(page.snapshot.responses, { [RESPONSE]: { base: null } });
  page.close();
  console.log("the page has followed the attempt back");
}
