import { subscribe, unsubscribe } from "node:diagnostics_channel";
import { candidateFileOf } from "@provatia/kernel-testing/candidate-files";
import {
  type Opening,
  startAttemptOf,
} from "@provatia/kernel-testing/management";
import {
  OPERATIONS,
  PLANETS,
  type TestPackage,
} from "@provatia/kernel-testing/test-packages";
import { eventWithinWait } from "@provatia/kernel-testing/waits";
import { expect, inject, test } from "vitest";

import {
  CandidateClient,
  type FileId,
  type ItemKey,
  MAX_WAIT_SECONDS,
  ProblemError,
  type ResponseId,
  type SaveId,
} from "../../src/index.ts";

const CHOICE_B = { RESPONSE: { base: { identifier: "ChoiceB" } } };
const RESPONSE = "RESPONSE" as ResponseId;
const FIRST_SAVE = "save-0001" as SaveId;
const SECOND_SAVE = "save-0002" as SaveId;

/** The first line of a PDF document of version 1.7. */
const PDF = "%PDF-1.7\n";

/**
 * A candidate session token of the form the kernel issues, which no kernel
 * issued.
 */
const UNKNOWN_CANDIDATE_SESSION_TOKEN = `ten_06hzp1s2bq4m9c7xk3d5r8tvwa_${"0".repeat(64)}`;

/**
 * A client of an attempt of the test of `testPackage` that `opening` sets
 * apart.
 */
async function connect(
  testPackage: TestPackage,
  opening: Opening = {},
): Promise<CandidateClient> {
  const { candidateSessionToken } = await startAttemptOf(testPackage, opening);
  return CandidateClient.connect({
    baseUrl: inject("kernel"),
    candidateSessionToken,
  });
}

/** The problem with which `refused` was rejected. */
async function problemOf(refused: Promise<unknown>): Promise<ProblemError> {
  const error: unknown = await refused.then(
    () => undefined,
    (error: unknown) => error,
  );
  expect(error).toBeInstanceOf(ProblemError);
  return error as ProblemError;
}

/**
 * Resolves once undici, the `fetch` of Node.js, reports on its diagnostics
 * channel that the headers of a request whose path contains `path` were
 * sent; rejects if that does not happen within the wait of
 * `@provatia/kernel-testing/waits`.
 */
function headersSent(path: string): Promise<void> {
  const channel = "undici:client:sendHeaders";
  return eventWithinWait(`the request to ${path}`, (occurred) => {
    const listener = (message: unknown) => {
      if (
        (message as { request: { path: string } }).request.path.includes(path)
      ) {
        occurred(undefined);
      }
    };
    subscribe(channel, listener);
    return () => {
      unsubscribe(channel, listener);
    };
  });
}

test("connecting learns the attempt the candidate session token is for", async () => {
  const client = await connect(PLANETS);
  expect(client.attempt).toMatch(/^att_[0-9a-z]{26}$/);
});

test("a candidate session token the kernel does not know is refused as unauthenticated", async () => {
  const refused = await problemOf(
    CandidateClient.connect({
      baseUrl: inject("kernel"),
      candidateSessionToken: UNKNOWN_CANDIDATE_SESSION_TOKEN,
    }),
  );
  expect(refused).toMatchObject({
    status: 401,
    problem: { status: 401, code: "unauthenticated" },
  });
});

test("the current item carries its markup, revision, responses, and moves", async () => {
  const client = await connect(PLANETS);
  const view = await client.item();
  expect(view).toMatchObject({
    attempt: client.attempt,
    item: "I1",
    revision: 0,
    responses: { RESPONSE: { base: null } },
    moves: { next: true, previous: false, end_test: true },
  });
  expect(view.markup).toContain("<qti-assessment-item");
  expect(view.markup).not.toContain("qti-correct-response");
  // More than one validity window, which is at least 600 seconds long.
  expect(view.asset_urls_valid_seconds).toBeGreaterThan(600);
});

test("a saved response is recorded, and a repeated save is not applied again", async () => {
  const client = await connect(PLANETS);
  const { item, revision } = await client.item();
  const save = { save: FIRST_SAVE, revision, responses: CHOICE_B };
  const saved = await client.save(item, save);
  expect(saved).toMatchObject({
    state: "in_progress",
    position: item,
    item,
    revision: 1,
    responses: CHOICE_B,
  });
  expect(await client.save(item, save)).toEqual(saved);
  expect((await client.item()).responses).toEqual(CHOICE_B);
});

/** kernel/api-conventions#Refusal reported by the TypeScript client library */
test("a save based on an old revision is refused with the current one", async () => {
  const client = await connect(PLANETS);
  const { item } = await client.item();
  await client.save(item, {
    save: FIRST_SAVE,
    revision: 0,
    responses: CHOICE_B,
  });
  const refused = await problemOf(
    client.save(item, { save: SECOND_SAVE, revision: 0, responses: CHOICE_B }),
  );
  expect(refused.problem).toMatchObject({
    status: 409,
    code: "stale_revision",
    current_revision: 1,
  });
});

test("moving answers with the item moved to, and a move from an old position is refused", async () => {
  const client = await connect(PLANETS);
  const { item } = await client.item();
  const moved = await client.move({
    save: crypto.randomUUID() as SaveId,
    from: item,
    move: "next",
  });
  expect(moved).toMatchObject({ item: "I2", moves: { previous: true } });
  const refused = await problemOf(
    client.move({
      save: crypto.randomUUID() as SaveId,
      from: item,
      move: "next",
    }),
  );
  expect(refused.problem.code).toBe("stale_position");
});

test("a submitted item is closed", async () => {
  const client = await connect(PLANETS);
  const { item } = await client.item();
  await client.save(item, {
    save: FIRST_SAVE,
    revision: 0,
    responses: CHOICE_B,
  });
  const submitted = await client.submit(item, {
    save: crypto.randomUUID() as SaveId,
    revision: 1,
  });
  expect(submitted).toMatchObject({ item, revision: 2, item_state: "closed" });
});

test("an uploaded file is recorded as the response, and downloaded as it was uploaded", async () => {
  const client = await connect(OPERATIONS);
  const { item, revision } = await client.item();
  const saved = await client.upload(
    item,
    { response: RESPONSE, save: FIRST_SAVE, revision, name: "report.pdf" },
    new Blob([PDF], { type: "application/pdf" }),
  );
  expect(saved).toMatchObject({
    item,
    revision: 1,
    responses: {
      RESPONSE: {
        base: { file: { mime: "application/pdf", name: "report.pdf" } },
      },
    },
  });
  const downloaded = await client.file(
    candidateFileOf(saved.responses[RESPONSE]) as FileId,
  );
  expect(downloaded.type).toBe("application/pdf");
  expect(await downloaded.text()).toBe(PDF);
});

test("a play is counted in the media interaction's response, once when it is repeated, and refused beyond max-plays", async () => {
  const client = await connect(OPERATIONS);
  const { item } = await client.item();
  const moved = await client.move({
    save: crypto.randomUUID() as SaveId,
    from: item,
    move: "item",
    item: "I4" as ItemKey,
  });
  if (!("item" in moved)) {
    throw new Error("the move to the media interaction ended the attempt");
  }
  const { item: media, revision } = moved;
  const play = { response: RESPONSE, save: FIRST_SAVE, revision };
  const counted = await client.play(media, play);
  expect(counted).toMatchObject({
    item: media,
    revision: revision + 1,
    responses: { RESPONSE: { base: { integer: 1 } } },
  });
  expect(await client.play(media, play)).toEqual(counted);
  await client.play(media, {
    response: RESPONSE,
    save: SECOND_SAVE,
    revision: counted.revision,
  });
  const refused = await problemOf(
    client.play(media, {
      response: RESPONSE,
      save: "play-0003" as SaveId,
      revision: counted.revision + 1,
    }),
  );
  expect(refused.problem).toMatchObject({ code: "invalid_response" });
  expect((await client.item()).responses).toEqual({
    RESPONSE: { base: { integer: 2 } },
  });
});

test("a saved comment is returned with the item", async () => {
  const client = await connect(OPERATIONS);
  const { item, revision } = await client.item();
  const saved = await client.comment(item, {
    save: FIRST_SAVE,
    revision,
    comment: "Check units",
  });
  expect(saved).toMatchObject({ item, revision: 1, comment: "Check units" });
  expect(await client.item()).toMatchObject({
    comments_allowed: true,
    comment: "Check units",
  });
});

test("the review of a completed attempt holds its items with their solutions, and the test feedback shown at its end", async () => {
  const client = await connect(OPERATIONS, {
    review_policy: "responses_and_solutions",
  });
  const refused = await problemOf(client.review());
  expect(refused.problem.code).toBe("attempt_not_completed");
  const { item } = await client.item();
  const moved = await client.move({
    save: crypto.randomUUID() as SaveId,
    from: item,
    move: "next",
  });
  if (!("item" in moved)) {
    throw new Error("the move out of the first item completed the attempt");
  }
  await client.save(moved.item, {
    save: FIRST_SAVE,
    revision: moved.revision,
    responses: CHOICE_B,
  });
  await client.submit(moved.item, {
    save: crypto.randomUUID() as SaveId,
    revision: moved.revision + 1,
  });
  await client.end();
  const review = await client.review();
  expect(review).toMatchObject({
    state: "completed",
    review_policy: "responses_and_solutions",
  });
  expect(review.items.find((entry) => entry.item === "I2")).toMatchObject({
    responses: CHOICE_B,
    correct_responses: CHOICE_B,
    outcomes: { SCORE: { base: { float: 1 } } },
  });
  expect(review.test_feedback.join("")).toContain(
    "You have finished the Mars report.",
  );
});

test("an ended attempt is completed and refuses further changes", async () => {
  const client = await connect(PLANETS);
  const { item } = await client.item();
  expect(await client.end()).toEqual({
    attempt: client.attempt,
    state: "completed",
    version: 1,
    position_change: "ended",
    awaiting_stage: false,
    remaining_times: [],
    time_warning_minutes: 5,
  });
  expect(await client.state()).toMatchObject({ state: "completed" });
  const refused = await problemOf(
    client.save(item, { save: FIRST_SAVE, revision: 0, responses: CHOICE_B }),
  );
  expect(refused.problem.code).toBe("attempt_not_in_progress");
});

// The longest wait, 55 s, outlasts the test's timeout: an answer within the
// test comes from the end, not from the wait elapsing.
test("a waiting request for the state returns when another request ends the attempt", async () => {
  const client = await connect(PLANETS);
  const { version } = await client.state();
  const reached = headersSent(`/attempts/${client.attempt}/state?`);
  const waited = client.state({ seen: version, seconds: MAX_WAIT_SECONDS });
  await reached;
  await client.end();
  expect(await waited).toMatchObject({
    state: "completed",
    version: version + 1,
  });
});

test("aborting a waiting request rejects it", async () => {
  const client = await connect(PLANETS);
  const { version } = await client.state();
  const abort = new AbortController();
  const reached = headersSent(`/attempts/${client.attempt}/state?`);
  const waited = client.state(
    { seen: version, seconds: MAX_WAIT_SECONDS },
    { signal: abort.signal },
  );
  await reached;
  abort.abort();
  await expect(waited).rejects.toMatchObject({ name: "AbortError" });
});
