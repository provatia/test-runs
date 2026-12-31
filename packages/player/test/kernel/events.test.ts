import { UnreadableSavesError } from "@provatia/attempt-controller";
import { nextEvent } from "@provatia/browser-testing/events";
import {
  focusedElement,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import { ProblemError } from "@provatia/kernel-client";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import { jsonResponse } from "@provatia/kernel-testing/responses";
import {
  defaultRegistry,
  interactionRenderer,
} from "@provatia/player-components";
import { storedSaves } from "@provatia/player-testing/indexed-db";
import { expect, inject, onTestFinished, test } from "vitest";
import { userEvent } from "vitest/browser";

import {
  AttemptCompletedEvent,
  AttemptLoadedEvent,
  PlayerFailedEvent,
  PositionChangedEvent,
} from "../../src/index.ts";
import {
  endTest,
  interceptRequests,
  openPlayer,
  placePlayer,
} from "./placed-player.ts";

/**
 * player/composition#Attempt loaded
 * player/composition#Position changes
 * player/composition#Attempt completed
 * services/api-conventions#Player embedded on another origin
 */
test("the player tells the host when the attempt is loaded, the position changes, and the attempt is completed", async () => {
  expect(location.origin).not.toBe(new URL(inject("kernel")).origin);
  const { attempt, candidateSessionToken } = await startAttemptOf(PLANETS);
  const element = placePlayer(candidateSessionToken);
  expect(
    await nextEvent<AttemptLoadedEvent>(element, AttemptLoadedEvent.type),
  ).toMatchObject({
    attempt,
    position: "I1",
  });

  const position = nextEvent<PositionChangedEvent>(
    element,
    PositionChangedEvent.type,
  );
  await userEvent.click(await whenShown(element, '[part="next"]'));
  expect((await position).position).toBe("I2");

  const completed = nextEvent<AttemptCompletedEvent>(
    element,
    AttemptCompletedEvent.type,
  );
  await endTest(element);
  expect(await completed).toMatchObject({
    attempt,
    change: "ended",
    allSaved: true,
  });
});

/**
 * A candidate session token of the form the kernel issues, which no kernel
 * issued.
 */
const UNKNOWN_CANDIDATE_SESSION_TOKEN = `ten_06hzp1s2bq4m9c7xk3d5r8tvwa_${"0".repeat(64)}`;

/** The kernel's refusal of a candidate session token that has expired. */
const UNAUTHENTICATED = {
  type: "about:blank",
  title: "Unauthorized",
  status: 401,
  code: "unauthenticated",
  detail: "the candidate session token has expired",
} as const;

/** player/composition#Unrecoverable error */
test("the player tells the host why when the kernel refuses the candidate session token", async () => {
  const element = placePlayer(UNKNOWN_CANDIDATE_SESSION_TOKEN);
  const failed = await nextEvent<PlayerFailedEvent>(
    element,
    PlayerFailedEvent.type,
  );
  const { error, isOpening } = failed;
  expect(isOpening).toBe(true);
  expect(error).toBeInstanceOf(ProblemError);
  expect(error).toMatchObject({
    status: 401,
    problem: { code: "unauthenticated" },
  });
});

test("a host that asks for the focus as the player tells of the attempt has it go to the first question", async () => {
  const element = await openPlayer(PLANETS);
  element.addEventListener(AttemptLoadedEvent.type, () => {
    void element.focusQuestion();
  });
  await expect.poll(() => focusedElement()?.getAttribute("part")).toBe("item");
});

test("the player tells the host of a refused candidate session token after the failure the attempt opened with", async () => {
  await nextEvent(await openPlayer(PLANETS), AttemptLoadedEvent.type);
  const { attempt, candidateSessionToken } = await startAttemptOf(PLANETS);
  // A record of a later version, in the database that the player before made.
  await storedSaves({
    put: [{ version: 2, id: "8d969eef6ecad3c29a3a629280e686cf", attempt }],
  });
  // The kernel refuses the waiting request for the state once the test
  // lets it, as it does once the candidate session token has expired.
  const refusing = Promise.withResolvers<undefined>();
  interceptRequests(
    ({ url }) => url.includes(`/attempts/${attempt}/state?`),
    async () => {
      await refusing.promise;
      return jsonResponse(UNAUTHENTICATED, 401, "application/problem+json");
    },
  );
  const element = placePlayer(candidateSessionToken);
  const opened = await nextEvent<PlayerFailedEvent>(
    element,
    PlayerFailedEvent.type,
  );
  expect(opened.error).toBeInstanceOf(UnreadableSavesError);
  expect(opened.isOpening).toBe(false);
  const refused = nextEvent<PlayerFailedEvent>(element, PlayerFailedEvent.type);
  refusing.resolve(undefined);
  expect((await refused).error).toMatchObject({
    status: 401,
    problem: UNAUTHENTICATED,
  });
});

test("the player tells the host when the kernel refuses a move", async () => {
  const element = await openPlayer(PLANETS);
  const next = await whenShown(element, '[part="next"]');
  interceptRequests(
    ({ method, url }) => method === "POST" && url.endsWith("/moves"),
    () =>
      Promise.resolve(
        jsonResponse(
          {
            type: "about:blank",
            title: "Unprocessable Entity",
            status: 422,
            code: "invalid_request",
            detail: "the move is not one",
          },
          422,
          "application/problem+json",
        ),
      ),
  );
  const failed = nextEvent<PlayerFailedEvent>(element, PlayerFailedEvent.type);
  await userEvent.click(next);
  expect((await failed).error).toMatchObject({
    problem: { code: "invalid_request" },
  });
});

test("the player tells the host when the module of an interaction's component fails to load", async () => {
  const builtIn = defaultRegistry.get("qti-choice-interaction");
  const failure = new Error("the module of the component cannot be fetched");
  defaultRegistry.define(
    "qti-choice-interaction",
    interactionRenderer("provatia-unloadable-interaction", () =>
      Promise.reject(failure),
    ),
  );
  onTestFinished(() => {
    if (builtIn !== undefined) {
      defaultRegistry.define("qti-choice-interaction", builtIn);
    }
  });
  const element = await openPlayer(PLANETS);
  const failed = await nextEvent<PlayerFailedEvent>(
    element,
    PlayerFailedEvent.type,
  );
  expect(failed.error).toBe(failure);
});
