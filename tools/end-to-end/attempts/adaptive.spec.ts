import { expect, type Page, test } from "@playwright/test";
import type { QtiValue } from "@provatia/kernel-client";
import {
  failEngineCall,
  releaseStage,
  type StageOperation,
} from "@provatia/kernel-testing/cat-engine";
import {
  deliverPackage,
  startAttempt,
} from "@provatia/kernel-testing/management";
import { TEMPLATES_ADAPTIVE } from "@provatia/kernel-testing/test-packages";
import { openHostPage } from "@provatia/player-testing/host-page";

import { activityTrail, result } from "./management.ts";
import {
  candidateClient,
  choose,
  moveNext,
  shownCompleted,
} from "./player-page.ts";
import { candidateRefusal } from "./refusals.ts";

/** The text the player shows while the attempt awaits a stage. */
const AWAITING_STAGE =
  "The next question is being chosen. It appears here by itself.";

/** The status with which the engine fails a call in its outage. */
const SERVICE_UNAVAILABLE = 503;

/** The seconds of `value`, a duration in the JSON binding of QTI values. */
function seconds(value: QtiValue | undefined): number {
  const duration =
    value !== undefined && "base" in value
      ? value.base?.["duration"]
      : undefined;
  const parts =
    typeof duration === "string"
      ? /^PT(?:(\d+)H)?(?:(\d+)M)?(?:(\d+(?:\.\d+)?)S)?$/.exec(duration)
      : null;
  if (parts === null) {
    throw new Error(`${JSON.stringify(value)} is no duration`);
  }
  const [, hours = "0", minutes = "0", rest = "0"] = parts;
  return Number(hours) * 3600 + Number(minutes) * 60 + Number(rest);
}

/**
 * Waits until `page` shows that the attempt awaits a stage, and returns
 * when it did, by the test's clock: within the interval the kernel counts
 * as the wait.
 */
async function awaitingSince(page: Page): Promise<number> {
  await expect(page.getByText(AWAITING_STAGE)).toBeVisible();
  return Date.now();
}

/**
 * Lets the engine send the stage it holds as its answer to `operation`, and
 * returns when, by the test's clock: within the interval the kernel counts
 * as the wait, which ends once the stage arrives.
 */
async function released(operation: StageOperation): Promise<number> {
  const at = Date.now();
  await releaseStage(operation);
  return at;
}

/**
 * kernel/adaptive-delivery#Next stage from the engine
 * kernel/adaptive-delivery#Engine outage
 * qti/test-processing#Engine outcomes
 * qti/test-processing#Waiting for an adaptive stage
 */
test("an adaptive section completes through an engine outage that fails a call, with the engine's outcomes, and its durations leave every wait out", async ({
  page,
}) => {
  const delivery = await deliverPackage(TEMPLATES_ADAPTIVE);
  const started = Date.now();
  const { attempt, candidateSessionToken } = await startAttempt(
    delivery,
    `adaptive-${Date.now()}`,
  );
  const client = await candidateClient(candidateSessionToken);
  await openHostPage(page, candidateSessionToken);
  const firstWaitSeen = await awaitingSince(page);
  const firstWait = (await released("createSession")) - firstWaitSeen;
  await expect(page.getByText("How many moons does Mars have?")).toBeVisible();
  await choose(page, "Two");

  // The engine fails the next Submit Results with 503, held until the test
  // lets it go, and answers the kernel's retry with the stage, held too:
  // an outage, in which the attempt's time stands still.
  await failEngineCall("submitResults", SERVICE_UNAVAILABLE);
  await moveNext(page);
  const outageSeen = await awaitingSince(page);
  const before = await client.state();
  expect(before.awaiting_stage).toBe(true);
  const refused = await candidateRefusal(client.item());
  expect(refused.problem.code).toBe("awaiting_stage");
  await page.reload();
  await expect(page.getByText(AWAITING_STAGE)).toBeVisible();
  await releaseStage("submitResults");
  await expect
    .poll(async () =>
      (await activityTrail(attempt)).filter(
        ({ kind, unit }) => kind === "cat_engine_failure" && unit === "S1",
      ),
    )
    .toHaveLength(1);
  const failed = await client.state();
  expect(failed.awaiting_stage).toBe(true);
  expect(failed.remaining_times).toEqual(before.remaining_times);
  const outage = (await released("submitResults")) - outageSeen;

  await expect(page.getByText("Which moon of Mars is larger?")).toBeVisible();
  await choose(page, "Phobos");
  await moveNext(page);
  // The engine ends the section, and with it the test.
  const lastWaitSeen = await awaitingSince(page);
  const lastWait = (await released("submitResults")) - lastWaitSeen;
  await shownCompleted(page);
  const ended = Date.now();

  const adaptive = await result(attempt);
  expect(adaptive.items.map(({ key }) => key)).toEqual(["MOONS", "LARGER"]);
  expect(adaptive.test_outcomes["THETA"]).toEqual({ base: { float: 0.7 } });
  const waited = (firstWait + outage + lastWait) / 1000;
  const elapsed = (ended - started) / 1000;
  expect(seconds(adaptive.test_outcomes["SECTION_TIME"])).toBeLessThan(
    elapsed - waited,
  );
  expect(seconds(adaptive.test_outcomes["TEST_TIME"])).toBeLessThan(
    elapsed - waited,
  );
});
