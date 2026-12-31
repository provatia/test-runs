import { ProblemError, type ResponseId } from "@provatia/kernel-client";
import { MAX_WAIT_MILLISECONDS } from "@provatia/kernel-testing/waits";
import { expect, test, vi } from "vitest";

import { pass } from "./clock.ts";
import { storeForEnvironment } from "./environment.ts";
import { takeWholePauses } from "./retries.ts";
import { FIRST_ITEM, ScriptedKernel } from "./scripted-kernel.ts";

takeWholePauses();

/** The refusal of a comment on an item whose session control allows none. */
const COMMENT_NOT_ALLOWED = {
  type: "about:blank",
  title: "Conflict",
  status: 409,
  code: "comment_not_allowed",
  detail: "item I1 allows no comment",
} as const;

/**
 * The response of a media interaction, which the stand-in's items declare
 * in the tests that give them one.
 */
const PLAYS = "PLAYS" as ResponseId;

/** The refusal of a play beyond the media interaction's `max-plays`. */
const PLAYS_EXHAUSTED = {
  type: "about:blank",
  title: "Unprocessable Content",
  status: 422,
  code: "invalid_response",
  detail: "the media of PLAYS may be played 2 times",
} as const;

test("a comment shows once the kernel saves it, and one the kernel refuses rejects and leaves the saved comment shown", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("comment"));
  try {
    expect(controller.snapshot.comment).toBeUndefined();
    await controller.comment(FIRST_ITEM, "Check units");
    expect(controller.snapshot.comment).toBe("Check units");
    kernel.refusal = COMMENT_NOT_ALLOWED;
    const refused = controller.comment(FIRST_ITEM, "Check the units again");
    await expect(refused).rejects.toBeInstanceOf(ProblemError);
    await expect(refused).rejects.toMatchObject({
      problem: COMMENT_NOT_ALLOWED,
    });
    expect(controller.snapshot.comment).toBe("Check units");
  } finally {
    controller.close();
  }
});

test("a play is sent as a play rather than a save, shown at once, and counted once when its acknowledgement is lost", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel([PLAYS]);
  const controller = await kernel.open(storeForEnvironment("play"));
  try {
    kernel.dropsAcknowledgments = true;
    const played = controller.play(FIRST_ITEM, PLAYS);
    expect(controller.snapshot.responses).toEqual({
      PLAYS: { base: { integer: 1 } },
    });
    await vi.waitFor(() => expect(kernel.plays).toHaveLength(1), {
      timeout: MAX_WAIT_MILLISECONDS,
    });
    kernel.dropsAcknowledgments = false;
    // The first pause before a request is sent again.
    await pass(1000);
    await played;
    const [first, second] = kernel.plays;
    expect(first).toMatchObject({ response: PLAYS, revision: 0 });
    expect(second).toEqual(first);
    expect(kernel.received).toEqual([]);
    expect(kernel.recorded).toEqual({ PLAYS: { base: { integer: 1 } } });
    expect(controller.snapshot.responses).toEqual({
      PLAYS: { base: { integer: 1 } },
    });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Play that an intermediary answers */
test("a play that an intermediary answers with 403 and a page of its own is counted once the kernel answers", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel([PLAYS]);
  const controller = await kernel.open(storeForEnvironment("play-proxied"));
  try {
    kernel.proxy = { route: "plays", status: 403 };
    const played = controller.play(FIRST_ITEM, PLAYS);
    await vi.waitFor(() => expect(kernel.proxiedAt).toHaveLength(1));
    kernel.proxy = undefined;
    await pass(1000);
    await played;
    expect(kernel.recorded).toEqual({ PLAYS: { base: { integer: 1 } } });
    expect(controller.snapshot.responses).toEqual({
      PLAYS: { base: { integer: 1 } },
    });
  } finally {
    controller.close();
  }
});

test("a play the kernel refuses rejects with the refusal, and the count before it shows again", async () => {
  const kernel = new ScriptedKernel([PLAYS]);
  const controller = await kernel.open(storeForEnvironment("play-refused"));
  try {
    kernel.refusal = PLAYS_EXHAUSTED;
    const error: unknown = await controller
      .play(FIRST_ITEM, PLAYS)
      .catch((refusal: unknown) => refusal);
    expect(error).toBeInstanceOf(ProblemError);
    expect(error).toMatchObject({ problem: PLAYS_EXHAUSTED });
    expect(controller.snapshot.responses).toEqual({ PLAYS: { base: null } });
  } finally {
    controller.close();
  }
});
