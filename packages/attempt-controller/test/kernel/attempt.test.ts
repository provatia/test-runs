import {
  CandidateClient,
  type FileId,
  type ItemKey,
  type QtiValue,
  type ResponseId,
  type SaveId,
} from "@provatia/kernel-client";
import { candidateFileOf } from "@provatia/kernel-testing/candidate-files";
import {
  issueCandidateSessionToken,
  startAttemptOf,
} from "@provatia/kernel-testing/management";
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { OPERATIONS, PLANETS } from "@provatia/kernel-testing/test-packages";
import { expect, inject, test } from "vitest";

import { fileData } from "../../src/file-response.ts";
import { AttemptController, fileValue } from "../../src/index.ts";
import { storeForEnvironment } from "../environment.ts";
import { firstSnapshot } from "../first-snapshot.ts";

const CHOICE_B = { RESPONSE: { base: { identifier: "ChoiceB" } } };

/** The response of each item of the planets and operations packages. */
const RESPONSE = "RESPONSE" as ResponseId;

/** The first item of the planets and operations packages. */
const FIRST = "I1" as ItemKey;

/** The operations package's drawing on an SVG canvas. */
const DRAWING = "I3" as ItemKey;

/** The operations package's media interaction, which plays twice at most. */
const MEDIA = "I4" as ItemKey;

/** Two mebibytes, the size of the PNG file the upload is given. */
const TWO_MEBIBYTES = 2 * 1024 * 1024;

/**
 * A photograph of noise: each pixel's colour is a hash of its place, which
 * deflate cannot compress, so that its PNG file holds over
 * {@link TWO_MEBIBYTES}.
 */
const NOISE = {
  width: 840,
  height: 840,
  colorAt: (x: number, y: number) => {
    let hash = Math.imul((x << 16) ^ y, 0x9e3779b1) >>> 0;
    hash = Math.imul(hash ^ (hash >>> 15), 0x2c1b3c6d) >>> 0;
    hash ^= hash >>> 12;
    return [hash & 0xff, (hash >>> 8) & 0xff, (hash >>> 16) & 0xff] as const;
  },
};

/** The first line of a PDF document of version 1.7. */
const PDF = "%PDF-1.7\n";

/** {@link PDF}, as an upload interaction reports it. */
const REPORTED_PDF = {
  base: {
    file: { name: "report.pdf", mime: "application/pdf", data: btoa(PDF) },
  },
};

/** The feedback of the operations package's I2 for the correct choice. */
const RIGHT = "Mars is the red planet.";

/** The feedback of the operations package's I2 for any other choice. */
const WRONG = "Think of the colour of rust.";

/** The test feedback the operations package shows at the end. */
const FINISHED = "You have finished the Mars report.";

/** Opens the attempt `candidateSessionToken` is for, with a store of its own. */
function open(candidateSessionToken: string): Promise<AttemptController> {
  return AttemptController.open(
    { baseUrl: inject("kernel"), candidateSessionToken },
    { store: storeForEnvironment(`kernel-${candidateSessionToken}`) },
  );
}

/** A client of the kernel under test for `candidateSessionToken`. */
function connect(candidateSessionToken: string): Promise<CandidateClient> {
  return CandidateClient.connect({
    baseUrl: inject("kernel"),
    candidateSessionToken,
  });
}

test("the tests run without a DOM in Node.js and with one in the browser", () => {
  expect(typeof document !== "undefined").toBe(
    inject("environment") === "browser",
  );
});

/**
 * player/attempt-controller#Custom interface on the attempt controller
 * player/attempt-controller#Running without a DOM
 *
 * The project that runs in Node.js verifies the second scenario.
 */
test("a candidate completes an attempt through the controller", async () => {
  const { attempt, candidateSessionToken } = await startAttemptOf(PLANETS);
  const controller = await open(candidateSessionToken);
  try {
    expect(controller.snapshot).toMatchObject({
      state: "in_progress",
      item: { item: "I1" },
      responses: { RESPONSE: { base: null } },
    });
    controller.respond(FIRST, RESPONSE, CHOICE_B.RESPONSE);
    expect(controller.snapshot.responses).toEqual(CHOICE_B);
    const highlight = (await controller.highlights()).highlight(
      { kind: "item", identifier: FIRST },
      0,
      5,
      "Which",
    );
    (await controller.highlights()).writeNote(highlight.id, "Check the year");
    expect(controller.snapshot.highlights).toEqual([
      { ...highlight, note: "Check the year" },
    ]);
    await controller.navigate({ move: "next" });
    expect(controller.snapshot.item?.item).toBe("I2");
    // Going back retrieves the item from the kernel, with the response it
    // recorded.
    await controller.navigate({ move: "previous" });
    expect(controller.snapshot).toMatchObject({
      item: { item: "I1" },
      responses: CHOICE_B,
    });
    await controller.submit();
    await controller.end();
    expect(controller.snapshot).toMatchObject({
      state: "completed",
      item: undefined,
      highlights: [],
      failure: undefined,
    });
    expect(
      await (await connect(await issueCandidateSessionToken(attempt))).state(),
    ).toMatchObject({
      state: "completed",
    });
  } finally {
    controller.close();
  }
});

test("an ending made from another connection is adopted", async () => {
  const { attempt, candidateSessionToken } = await startAttemptOf(PLANETS);
  const controller = await open(candidateSessionToken);
  try {
    await (await connect(await issueCandidateSessionToken(attempt))).end();
    const ended = await firstSnapshot(
      controller,
      (snapshot) => snapshot.state === "completed",
    );
    expect(ended.item).toBeUndefined();
  } finally {
    controller.close();
  }
});

test("a move made from another connection is adopted", async () => {
  const { attempt, candidateSessionToken } = await startAttemptOf(PLANETS);
  const controller = await open(candidateSessionToken);
  try {
    await (
      await connect(await issueCandidateSessionToken(attempt))
    ).move({
      save: crypto.randomUUID() as SaveId,
      from: "I1" as ItemKey,
      move: "next",
    });
    const moved = await firstSnapshot(
      controller,
      (snapshot) => snapshot.item?.item === "I2",
    );
    expect(moved.item?.moves.previous).toBe(true);
  } finally {
    controller.close();
  }
});

test("a candidate takes a break after an answer, returns to the question by another connection, and takes a second one", async () => {
  const { attempt, candidateSessionToken } = await startAttemptOf(PLANETS, {
    pnpDocument: pnpDocument(
      "<environment><breaks>true</breaks></environment>",
    ),
  });
  const controller = await open(candidateSessionToken);
  try {
    expect(controller.snapshot.breaks).toEqual({
      state: "none",
      secondsLeft: undefined,
    });
    controller.respond(FIRST, RESPONSE, CHOICE_B.RESPONSE);
    await controller.takeBreak();
    expect(controller.snapshot).toMatchObject({
      state: "suspended",
      breaks: { state: "running" },
      item: undefined,
    });
    const other = await connect(await issueCandidateSessionToken(attempt));
    const current = (await other.state()).breaks?.current;
    if (current === undefined) {
      throw new Error("the state names no break");
    }
    await other.returnFromBreak({ break: current });
    const returned = await firstSnapshot(
      controller,
      (snapshot) => snapshot.item !== undefined,
    );
    expect(returned).toMatchObject({
      state: "in_progress",
      breaks: { state: "none" },
      item: { item: FIRST },
      responses: CHOICE_B,
    });
    await controller.takeBreak();
    await controller.returnFromBreak();
    expect(controller.snapshot).toMatchObject({
      state: "in_progress",
      item: { item: FIRST },
    });
  } finally {
    controller.close();
  }
});

test("a candidate uploads a file, comments, receives feedback, and reviews the completed attempt", async () => {
  const { candidateSessionToken } = await startAttemptOf(OPERATIONS, {
    review_policy: "responses_and_solutions",
  });
  const controller = await open(candidateSessionToken);
  try {
    expect(controller.snapshot.item).toMatchObject({
      item: "I1",
      comments_allowed: true,
    });
    controller.respond(FIRST, RESPONSE, REPORTED_PDF);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    await controller.comment(FIRST, "Check units");
    expect(controller.snapshot.comment).toBe("Check units");

    await controller.navigate({ move: "next" });
    controller.respond("I2" as ItemKey, RESPONSE, CHOICE_B.RESPONSE);
    expect(controller.snapshot.item?.item_state).toBe("interacting");
    await controller.submit();
    expect(controller.snapshot.item?.item_state).toBe("closed");
    expect(controller.snapshot.item?.markup).toContain(RIGHT);
    expect(controller.snapshot.item?.markup).not.toContain(WRONG);
    // Going back retrieves the item with the response that refers to the
    // file the kernel keeps under the attempt, and the comment it saved.
    await controller.navigate({ move: "previous" });
    const report = controller.snapshot.responses[RESPONSE];
    expect(controller.snapshot).toMatchObject({
      item: { item: "I1", item_state: "interacting" },
      responses: {
        RESPONSE: {
          base: { file: { mime: "application/pdf", name: "report.pdf" } },
        },
      },
      comment: "Check units",
    });
    const file = candidateFileOf(report);
    const kept = await (
      await connect(candidateSessionToken)
    ).file(file as FileId);
    expect(kept.type).toBe("application/pdf");
    expect(await kept.text()).toBe(PDF);

    await controller.end();
    const { review } = await firstSnapshot(
      controller,
      (snapshot) => snapshot.review !== undefined,
    );
    const reviewed = (item: string) =>
      review?.items.find((entry) => entry.item === item);
    expect(review?.review_policy).toBe("responses_and_solutions");
    expect(reviewed("I1")).toMatchObject({
      responses: {
        RESPONSE: {
          base: {
            file: { mime: "application/pdf", name: "report.pdf", id: file },
          },
        },
      },
    });
    expect(reviewed("I2")).toMatchObject({
      responses: CHOICE_B,
      correct_responses: CHOICE_B,
      outcomes: { SCORE: { base: { float: 1 } } },
    });
    expect(reviewed("I2")?.markup).toContain(RIGHT);
    expect(review?.test_feedback.join("")).toContain(FINISHED);

    // Opened again, the completed attempt shows its review.
    const reopened = await open(candidateSessionToken);
    try {
      const { review: again } = await firstSnapshot(
        reopened,
        (snapshot) => snapshot.review !== undefined,
      );
      expect(again?.items.map(({ item }) => item)).toEqual(
        review?.items.map(({ item }) => item),
      );
    } finally {
      reopened.close();
    }
  } finally {
    controller.close();
  }
});

/**
 * player/attempt-controller#File uploaded without a DOM
 *
 * Node.js has no DOM, so the project that runs there verifies it.
 */
test.runIf(inject("environment") === "node")(
  "a 2 MB PNG file given for the upload interaction is kept by the kernel under the attempt, and the response refers to it",
  async () => {
    // The encoder of the repository's images, which Node.js alone runs.
    const { png } = await import("@provatia/media-testing/png");
    const photo = new Blob([new Uint8Array(png(NOISE))], { type: "image/png" });
    expect(photo.size).toBeGreaterThan(TWO_MEBIBYTES);
    const { candidateSessionToken } = await startAttemptOf(OPERATIONS);
    const controller = await open(candidateSessionToken);
    try {
      controller.respond(FIRST, RESPONSE, await fileValue(photo, "photo.png"));
      const { responses } = await firstSnapshot(
        controller,
        (snapshot) => snapshot.saves[RESPONSE] === "saved",
      );
      expect(responses).toMatchObject({
        RESPONSE: { base: { file: { mime: "image/png", name: "photo.png" } } },
      });
      const kept = await (
        await connect(candidateSessionToken)
      ).file(candidateFileOf(responses[RESPONSE]) as FileId);
      expect(kept.type).toBe("image/png");
      expect(new Uint8Array(await kept.arrayBuffer())).toEqual(
        new Uint8Array(await photo.arrayBuffer()),
      );
    } finally {
      controller.close();
    }
  },
);

test("a media interaction's plays reach the kernel through the controller's play operation", async () => {
  const { candidateSessionToken } = await startAttemptOf(OPERATIONS);
  const controller = await open(candidateSessionToken);
  try {
    await controller.navigate({ move: "item", item: MEDIA });
    await controller.play(MEDIA, RESPONSE);
    await controller.play(MEDIA, RESPONSE);
    const twice = { RESPONSE: { base: { integer: 2 } } };
    expect(controller.snapshot.responses).toEqual(twice);
    // A third play is beyond the interaction's max-plays.
    const refusal: unknown = await controller
      .play(MEDIA, RESPONSE)
      .catch((error: unknown) => error);
    expect(refusal).toMatchObject({ problem: { code: "invalid_response" } });
    expect(controller.snapshot.responses).toEqual(twice);
    expect(
      (await (await connect(candidateSessionToken)).item()).responses,
    ).toEqual(twice);
  } finally {
    controller.close();
  }
});

test("a drawing the kernel holds as a file is shown with its bytes when the item is retrieved again", async () => {
  const { candidateSessionToken } = await startAttemptOf(OPERATIONS);
  const first = await open(candidateSessionToken);
  let drawing: QtiValue;
  try {
    await first.navigate({ move: "item", item: DRAWING });
    // The kernel keeps the bytes as they are given.
    drawing = await fileValue(new Blob(["drawn"], { type: "image/png" }));
    first.respond(DRAWING, RESPONSE, drawing);
    await firstSnapshot(
      first,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
  } finally {
    first.close();
  }

  // Opened on another device, which holds nothing of the attempt.
  const second = await open(candidateSessionToken);
  try {
    expect(second.snapshot.item?.item).toBe(DRAWING);
    await expect
      .poll(() => {
        const shown = second.snapshot.responses[RESPONSE];
        return shown === undefined ? undefined : fileData(shown);
      })
      .toBe(fileData(drawing));
    expect(second.snapshot.responses[RESPONSE]).toMatchObject({
      base: { file: { mime: "image/png" } },
    });
    expect(candidateFileOf(second.snapshot.responses[RESPONSE])).toMatch(
      /^fil_/,
    );
  } finally {
    second.close();
  }
});
