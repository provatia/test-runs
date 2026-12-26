/**
 * The files the upload and drawing interactions report for their rendering
 * fixtures, given to the attempt controller as the player gives it each
 * response, kept by the kernel byte for byte, and drawn again from the
 * kernel's file, which the attempt controller gives the item renderer.
 */
import { AttemptController, memoryStore } from "@provatia/attempt-controller";
import {
  CandidateClient,
  type FileId,
  type ItemKey,
  type QtiValue,
  type ResponseId,
} from "@provatia/kernel-client";
import { candidateFileOf } from "@provatia/kernel-testing/candidate-files";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { OPERATIONS } from "@provatia/kernel-testing/test-packages";
import { perform } from "@provatia/player-testing/actions";
import type { ItemAction } from "@provatia/player-testing/fixture-actions";
// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";
import { expect, inject, test } from "vitest";

import { ResponseChangedEvent, RetrieveFileEvent } from "../../src/index.ts";
import { bodyRoot, placeInPage } from "../placed-item.ts";
import { presentation, RENDERING_FIXTURES } from "../rendering/fixtures.ts";

/** The response of each item of the operations package. */
const RESPONSE = "RESPONSE" as ResponseId;

/** The operations package's drawing on an SVG canvas. */
const DRAWING = "I3" as ItemKey;

/**
 * The item of the operations package that each fixture's file answers: an
 * upload interaction that accepts PDF, and a drawing on an SVG canvas.
 */
const ANSWERS = [
  { fixture: "rendering/upload/accepted-type", item: "I1" as ItemKey },
  { fixture: "rendering/drawing/svg-canvas", item: DRAWING },
];

/**
 * The response the interaction of the fixture `id` reports once the
 * fixture's actions are performed by pointer.
 */
async function reported(id: string): Promise<QtiValue> {
  const found = RENDERING_FIXTURES.find((fixture) => fixture.id === id);
  if (found === undefined) {
    throw new Error(`no rendering fixture ${id}`);
  }
  const { markup, base } = presentation(id, found.fixture);
  const item = document.createElement("provatia-item");
  item.base = base;
  item.markup = markup;
  let value: QtiValue | undefined;
  item.addEventListener(ResponseChangedEvent.type, (event) => {
    value = event.value;
  });
  placeInPage(item);
  try {
    await item.updateComplete;
    // Neither fixture has a break.
    for (const action of (found.fixture.actions ?? []) as ItemAction[]) {
      await perform(item, action, "pointer");
    }
  } finally {
    item.remove();
  }
  if (value === undefined) {
    throw new Error(`the interaction of ${id} reports no response`);
  }
  return value;
}

/**
 * The media type and the bytes in base64 of the file `value` holds, as
 * reported.
 */
function reportedFile(value: QtiValue): { mime: string; data: string } {
  return ("base" in value ? value.base?.["file"] : {}) as {
    mime: string;
    data: string;
  };
}

/** The media type and the bytes of the file `value` holds, as reported. */
function sentFile(value: QtiValue): { mime: string; bytes: Uint8Array } {
  const { mime, data } = reportedFile(value);
  return {
    mime,
    bytes: Uint8Array.from(atob(data), (character) => character.charCodeAt(0)),
  };
}

/** The pixels `canvas` shows. */
function pixelsOf(canvas: HTMLCanvasElement): Uint8ClampedArray | undefined {
  return canvas
    .getContext("2d")
    ?.getImageData(0, 0, canvas.width, canvas.height).data;
}

/**
 * The pixels of the image the file response `value` holds, drawn at
 * `width` by `height`.
 */
async function drawnPixels(
  value: QtiValue,
  width: number,
  height: number,
): Promise<Uint8ClampedArray | undefined> {
  const { mime, data } = reportedFile(value);
  const image = new Image();
  image.src = `data:${mime};base64,${data}`;
  await image.decode();
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  canvas.getContext("2d")?.drawImage(image, 0, 0, width, height);
  return pixelsOf(canvas);
}

/**
 * player/rendering#Upload
 * player/rendering#Drawing on an image no browser writes
 */
test("the files the upload and drawing interactions report are uploaded, and the kernel keeps each byte for byte with its media type", async () => {
  const { candidateSessionToken } = await startAttemptOf(OPERATIONS, {
    review_policy: "responses",
  });
  const connection = { baseUrl: inject("kernel"), candidateSessionToken };
  const controller = await AttemptController.open(connection, {
    store: memoryStore(),
  });
  try {
    const sent = new Map<ItemKey, QtiValue>();
    for (const { fixture, item } of ANSWERS) {
      const value = await reported(fixture);
      if (controller.snapshot.item?.item !== item) {
        await controller.navigate({ move: "item", item });
      }
      controller.respond(item, RESPONSE, value);
      await expect
        .poll(() => controller.snapshot.saves[RESPONSE])
        .toBe("saved");
      sent.set(item, value);
    }
    await controller.end();
    await expect.poll(() => controller.snapshot.review).toBeDefined();

    const client = await CandidateClient.connect(connection);
    const reviewed = controller.snapshot.review?.items ?? [];
    for (const [item, value] of sent) {
      const recorded = reviewed.find((entry) => entry.item === item);
      const kept = await client.file(
        candidateFileOf(recorded?.responses[RESPONSE]) as FileId,
      );
      const { mime, bytes } = sentFile(value);
      expect(kept.type, `the media type of ${item}'s file`).toBe(mime);
      expect(new Uint8Array(await kept.arrayBuffer())).toEqual(bytes);
    }
  } finally {
    controller.close();
  }
});

test("a drawing the kernel holds as a file is drawn again from that file when its item is retrieved again", async () => {
  const { candidateSessionToken } = await startAttemptOf(OPERATIONS);
  const connection = { baseUrl: inject("kernel"), candidateSessionToken };
  const drawing = await reported("rendering/drawing/svg-canvas");
  const first = await AttemptController.open(connection, {
    store: memoryStore(),
  });
  try {
    await first.navigate({ move: "item", item: DRAWING });
    first.respond(DRAWING, RESPONSE, drawing);
    await expect.poll(() => first.snapshot.saves[RESPONSE]).toBe("saved");
  } finally {
    first.close();
  }

  // Opened on another device, which holds nothing of the attempt: the
  // item renderer is given what the controller shows.
  const second = await AttemptController.open(connection, {
    store: memoryStore(),
  });
  const item = document.createElement("provatia-item");
  try {
    item.addEventListener(RetrieveFileEvent.type, (event) => {
      event.bytes = second.file(event.file);
    });
    item.base = inject("kernel");
    item.markup = second.snapshot.item?.markup;
    item.responses = second.snapshot.responses;
    placeInPage(item);
    await item.updateComplete;
    const canvas = bodyRoot(item)
      .querySelector("provatia-drawing-interaction")
      ?.shadowRoot?.querySelector("canvas");
    if (canvas === null || canvas === undefined) {
      throw new Error("the drawing interaction shows no canvas");
    }
    const expected = await drawnPixels(drawing, canvas.width, canvas.height);
    await expect.poll(() => pixelsOf(canvas)).toEqual(expected);
  } finally {
    item.remove();
    second.close();
  }
});
