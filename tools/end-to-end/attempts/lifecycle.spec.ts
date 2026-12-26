import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";
import { openHostPage } from "@provatia/player-testing/host-page";
import type { ItemKey, SaveId } from "@provatia/kernel-client";
import {
  deliverPackage,
  resumeAttempt,
  startAttempt,
  suspendAttempt,
  terminateAttempt,
} from "@provatia/kernel-testing/management";
import { CONTENT, TEMPLATES } from "@provatia/kernel-testing/test-packages";

import { EventLogFollower, type LoggedEvent, readEvents } from "./event-log.ts";
import {
  addItemVersion,
  eraseCandidate,
  rescoreDelivery,
  result,
  retrieveAttempt,
  supplyScores,
} from "./management.ts";
import {
  answerSum,
  candidateClient,
  endTest,
  moveNext,
  productOperand,
  sumOperands,
} from "./player-page.ts";
import { candidateRefusal, refusal } from "./refusals.ts";

/** The text the player shows while the attempt is suspended. */
const SUSPENDED =
  "Paused. Your answers are kept, and you can go on here as soon as the pause is over.";

/**
 * The product item with its answer key changed from twice the drawn operand
 * to three times it.
 */
const PRODUCT_TIMES_THREE = readFileSync(
  new URL(`${TEMPLATES.directory}items/product.xml`, CONTENT),
  "utf8",
).replace(
  '<qti-base-value base-type="integer">2</qti-base-value>',
  '<qti-base-value base-type="integer">3</qti-base-value>',
);

/** The score the scorer gives the essay. */
const ESSAY_SCORE = {
  key: "ESSAY",
  outcome: "SCORE",
  value: { base: { float: 4 } },
} as const;

/** The scores a rater supplies for the essay. */
const ESSAY_SCORES = { scorer: "rater-12", scores: [ESSAY_SCORE] } as const;

/** The types of the events of `events` about any of `resources`, in order. */
function typesAbout(
  events: readonly LoggedEvent[],
  ...resources: string[]
): string[] {
  return events
    .filter(({ resource }) => resources.includes(resource.id ?? ""))
    .map(({ type }) => type);
}

/**
 * kernel/attempts#Candidate save while suspended
 * kernel/results#Score above the declared maximum
 * kernel/results#Score accepted
 * kernel/results#Wrong answer key corrected
 * kernel/attempts#Erasure request
 * kernel/events#Reading twice
 */
test("an attempt suspended and resumed, scored, rescored, and erased, each step seen through the API and recorded once in the event log", async ({
  page,
}) => {
  const follower = await EventLogFollower.fromEnd();
  // Stopped also when the test fails, so that no read outlives it.
  try {
    const processed = () => follower.processed();
    const delivery = await deliverPackage(TEMPLATES);
    const candidate = `erased-${Date.now()}`;
    const { attempt, candidateSessionToken } = await startAttempt(
      delivery,
      candidate,
    );
    const client = await candidateClient(candidateSessionToken);

    await openHostPage(page, candidateSessionToken);
    const { a, b } = await sumOperands(page);
    await suspendAttempt(attempt);
    await expect(page.getByText(SUSPENDED)).toBeVisible();
    const refused = await candidateRefusal(
      client.save("SUM" as ItemKey, {
        save: "save-suspended" as SaveId,
        revision: 0,
        responses: {},
      }),
    );
    expect(refused.problem.code).toBe("attempt_suspended");
    await resumeAttempt(attempt);
    await expect(page.getByText(SUSPENDED)).toBeHidden();

    await answerSum(page, candidateSessionToken, a + b);
    await moveNext(page);
    const c = await productOperand(page);
    await page.getByRole("textbox").fill(String(c * 2));
    await moveNext(page);
    await expect(page.getByText("Why is Mars red?")).toBeVisible();
    await page.getByRole("textbox").fill("Its dust holds iron oxide.");
    await endTest(page);

    const completed = await result(attempt);
    expect([completed.status, completed.revision]).toEqual([
      "pending_external_scoring",
      1,
    ]);
    const aboveMaximum = await refusal(
      supplyScores(attempt, {
        ...ESSAY_SCORES,
        scores: [{ ...ESSAY_SCORE, value: { base: { float: 7 } } }],
      }),
    );
    expect([aboveMaximum.status, aboveMaximum.code]).toEqual([
      422,
      "invalid_request",
    ]);
    expect(await result(attempt)).toEqual(completed);
    const scored = await supplyScores(attempt, ESSAY_SCORES);
    expect([scored.status, scored.revision, scored.reason]).toEqual([
      "final",
      2,
      "external_score",
    ]);
    expect(scored.change).toEqual({ kind: "external_score", ...ESSAY_SCORES });
    expect(
      scored.items.find(({ key }) => key === "ESSAY")?.outcomes["SCORE"],
    ).toEqual(ESSAY_SCORE.value);
    expect(await result(attempt)).toEqual(scored);

    // Another candidate's attempt ends before it presents the product item,
    // so that the rescoring leaves its result as it was.
    const other = await startAttempt(delivery, `kept-${Date.now()}`);
    await terminateAttempt(other.attempt);
    const otherResult = await result(other.attempt);
    const product = completed.items.find(({ key }) => key === "PRODUCT");
    if (product === undefined) {
      throw new Error("the result holds no product item");
    }
    const version = await addItemVersion(product.item, PRODUCT_TIMES_THREE);
    await rescoreDelivery(delivery, product.item, version);
    await expect
      .poll(() => typesAbout(processed(), delivery))
      .toEqual(["delivery.created", "delivery.rescored"]);
    const rescored = await result(attempt);
    expect([rescored.revision, rescored.reason]).toEqual([3, "rescored"]);
    expect(rescored.items.find(({ key }) => key === "PRODUCT")).toMatchObject({
      delivered_version: product.delivered_version,
      scored_version: version,
      outcomes: { SCORE: { base: { float: 0 } } },
    });
    expect(await result(other.attempt)).toEqual(otherResult);

    // The candidate has attempts in three deliveries when erased.
    const attempts = [
      attempt,
      (await startAttempt(await deliverPackage(TEMPLATES), candidate)).attempt,
      (await startAttempt(await deliverPackage(TEMPLATES), candidate)).attempt,
    ];
    const erasure = await eraseCandidate(candidate);
    for (const erased of attempts) {
      const absent = await refusal(retrieveAttempt(erased));
      expect([absent.status, absent.code]).toEqual([404, "not_found"]);
    }
    expect((await refusal(result(attempt))).status).toBe(404);
    expect(await result(other.attempt)).toEqual(otherResult);
    const erasedEvents = () =>
      processed().filter(
        ({ type, state }) =>
          type === "candidate.erased" && state["erasure"] === erasure,
      );
    await expect.poll(() => erasedEvents().length).toBe(1);
    await follower.stop();

    const events = processed();
    // The event lists each attempt erased once, in no stated order.
    const [erased] = erasedEvents();
    const listed = erased?.state["attempts"] as readonly string[] | undefined;
    expect(erased?.state).toEqual({ erasure, attempts: listed });
    expect([...(listed ?? [])].sort()).toEqual([...attempts].sort());
    expect(
      events
        .filter(({ resource }) => resource.id === delivery)
        .map(({ type, state }) => ({ type, state })),
    ).toEqual([
      { type: "delivery.created", state: expect.any(Object) as unknown },
      {
        type: "delivery.rescored",
        state: { attempts_skipped: 0, skipped: [] },
      },
    ]);
    expect(new Set(events.map(({ position }) => position)).size).toBe(
      events.length,
    );
    expect(typesAbout(events, attempt, completed.id)).toEqual([
      "attempt.started",
      "attempt.suspended",
      "attempt.resumed",
      "attempt.completed",
      "result.created",
      "result.finalized",
      "result.revised",
    ]);
    const first = await readEvents(follower.start);
    const second = await readEvents(follower.start);
    expect(second.events.slice(0, events.length)).toEqual(events);
    expect(second.events.slice(0, first.events.length)).toEqual(first.events);
  } finally {
    await follower.stop();
  }
});
