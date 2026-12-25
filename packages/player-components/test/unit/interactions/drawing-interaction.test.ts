import type { QtiValue, ResponseId } from "@provatia/kernel-client";
import {
  activate,
  draw,
  MODALITIES,
} from "@provatia/player-testing/modalities";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import {
  RenderingFailedEvent,
  UnloadableImageError,
} from "../../../src/index.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { placeInteraction, type Placement } from "../../placed-item.ts";

/**
 * A drawing interaction on the image `canvas`, of 300 by 200 and transparent
 * as a PNG, which the page serves, shown `scale` times as large.
 */
function canvasOf(canvas: string, scale = 1): string {
  const { href } = new URL(`/test/images/${canvas}`, location.origin);
  return itemMarkup(
    `<qti-drawing-interaction response-identifier="RESPONSE"><qti-prompt>Draw the path of a ball.</qti-prompt><img src="${href}" alt="A blank canvas" width="${String(300 * scale)}" height="${String(200 * scale)}"/></qti-drawing-interaction>`,
    '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>',
  );
}

/** Waits until `canvas` takes a line, its image loaded. */
async function drawable(canvas: Element): Promise<void> {
  await expect.poll(() => canvas.getAttribute("aria-disabled")).toBeNull();
}

/**
 * The drawing interaction of `markup`, whose images the page serves, placed
 * as `shown` asks, and its canvas.
 */
async function placeCanvas(markup: string, shown?: Placement) {
  const placed = await placeInteraction(
    markup,
    "provatia-drawing-interaction",
    { base: location.origin, ...shown },
  );
  const canvas = placed.component.shadowRoot?.querySelector("canvas");
  if (!canvas) {
    throw new Error("the interaction shows no canvas");
  }
  if (shown?.readOnly !== true && !markup.includes("missing")) {
    await drawable(canvas);
  }
  return { ...placed, canvas };
}

/** The image a file response holds, decoded. */
async function imageOf(value: QtiValue | undefined) {
  const file = (value as { base: { file: { mime: string; data: string } } })
    .base.file;
  const image = new Image();
  image.src = `data:${file.mime};base64,${file.data}`;
  await image.decode();
  const canvas = document.createElement("canvas");
  canvas.width = image.naturalWidth;
  canvas.height = image.naturalHeight;
  const context = canvas.getContext("2d");
  context?.drawImage(image, 0, 0);
  return { file, image, context };
}

/**
 * player/rendering#Drawing
 */
test("a line drawn on a PNG canvas records a PNG file of the canvas's size holding the line", async () => {
  const { canvas, reported } = await placeCanvas(canvasOf("canvas.png"));
  canvas.focus();
  // From the centre, 150 100, ten to the left, a point, then twenty to the
  // right, a second point: a line from 140 100 to 160 100.
  await userEvent.keyboard(
    "{Shift>}{ArrowLeft}{/Shift} {Shift>}{ArrowRight}{ArrowRight}{/Shift} {Escape}",
  );
  const { file, image, context } = await imageOf(reported.get("RESPONSE"));
  expect(file.mime).toBe("image/png");
  expect([image.naturalWidth, image.naturalHeight]).toEqual([300, 200]);
  expect(context?.getImageData(150, 100, 1, 1).data[3]).toBe(255);
  expect(context?.getImageData(150, 50, 1, 1).data[3]).toBe(0);
});

test("a canvas whose image is a JPEG records a JPEG, and clearing every line records no file", async () => {
  const { component, canvas, reported } = await placeCanvas(
    canvasOf("canvas.jpg"),
  );
  canvas.focus();
  await userEvent.keyboard(" {Escape}");
  expect(
    (reported.get("RESPONSE") as { base: { file: { mime: string } } }).base.file
      .mime,
  ).toBe("image/jpeg");
  await component.updateComplete;
  const clear = [
    ...(component.shadowRoot?.querySelectorAll("button") ?? []),
  ].find((button) => button.textContent.trim() === "Clear");
  if (!clear) {
    throw new Error("the interaction offers no control that clears");
  }
  await userEvent.click(clear);
  expect(reported.get("RESPONSE")).toEqual({ base: null });
});

/** player/rendering#Image reached by the keyboard */
test("what the keys do is shown once the keyboard reaches the canvas, until the pointer presses it", async () => {
  const { component, canvas } = await placeCanvas(canvasOf("canvas.png"));
  const isShown = async () => {
    await component.updateComplete;
    return component.shadowRoot?.querySelector("#keys")?.checkVisibility();
  };
  expect(await isShown()).toBe(false);
  await userEvent.tab();
  expect(component.shadowRoot?.activeElement).toBe(canvas);
  expect(await isShown()).toBe(true);
  await userEvent.tab();
  expect(await isShown()).toBe(true);
  await userEvent.click(canvas);
  expect(await isShown()).toBe(false);
});

/** player/rendering#Drawing cleared by a slip */
test("what was cleared is brought back by the control that cleared it, until the candidate draws anew", async () => {
  const { item, component, canvas, reported } = await placeCanvas(
    canvasOf("canvas.png"),
  );
  const control = (text: string) =>
    [...(component.shadowRoot?.querySelectorAll("button") ?? [])].find(
      (button) => button.textContent.trim() === text,
    );
  const { clear, restore } = ENGLISH.strings.drawing;
  canvas.focus();
  // A line that has ended, and one that has not.
  await userEvent.keyboard(" {Escape}{Shift>}{ArrowLeft}{/Shift} ");
  await item.readResponses();
  await component.readResponse();
  const drawn = reported.get("RESPONSE");
  await userEvent.click(control(clear) ?? canvas);
  expect(reported.get("RESPONSE")).toEqual({ base: null });
  await userEvent.click(control(restore) ?? canvas);
  expect(reported.get("RESPONSE")).toEqual(drawn);
  await userEvent.click(control(clear) ?? canvas);
  canvas.focus();
  await userEvent.keyboard(" {Escape}");
  await component.updateComplete;
  expect(control(restore)).toBeUndefined();
  expect(control(clear)?.hasAttribute("aria-disabled")).toBe(false);
});

test("a drawing the response recorded before is shown on the canvas", async () => {
  const first = await placeCanvas(canvasOf("canvas.png"));
  first.canvas.focus();
  await userEvent.keyboard(" {Escape}");
  const drawn = first.reported.get("RESPONSE");
  first.item.remove();
  const { item, canvas } = await placeCanvas(canvasOf("canvas.png"));
  const responses: Readonly<Record<string, QtiValue>> = {
    RESPONSE: drawn ?? { base: null },
  };
  item.responses = responses;
  await expect
    .poll(() => canvas.getContext("2d")?.getImageData(150, 100, 1, 1).data[3])
    .toBe(255);
});

test("the control that clears refuses its activation while a drawing the response recorded before loads", async () => {
  const first = await placeCanvas(canvasOf("canvas.png"));
  first.canvas.focus();
  await userEvent.keyboard(" {Escape}");
  const drawn = first.reported.get("RESPONSE");
  first.item.remove();
  const { item, component, canvas, reported } = await placeCanvas(
    canvasOf("canvas.png"),
  );
  const responses: Readonly<Record<string, QtiValue>> = {
    RESPONSE: drawn ?? { base: null },
  };
  item.responses = responses;
  await component.updateComplete;
  const clear = [
    ...(component.shadowRoot?.querySelectorAll("button") ?? []),
  ].find((button) => button.textContent.trim() === "Clear");
  expect(clear?.getAttribute("aria-disabled")).toBe("true");
  clear?.click();
  await expect
    .poll(() => canvas.getContext("2d")?.getImageData(150, 100, 1, 1).data[3])
    .toBe(255);
  expect(reported.has("RESPONSE")).toBe(false);
});

/** player/rendering#Drawing over a file still to come */
test("a drawing whose bytes are still to come takes no line, which would be recorded without it, and takes one over it once they have", async () => {
  const first = await placeCanvas(canvasOf("canvas.png"));
  first.canvas.focus();
  await userEvent.keyboard(" {Escape}");
  const { file } = (
    first.reported.get("RESPONSE") as {
      base: { file: { mime: string; data: string } };
    }
  ).base;
  first.item.remove();
  const held = (data?: string): Readonly<Record<string, QtiValue>> => ({
    RESPONSE: {
      base: {
        file: {
          mime: file.mime,
          id: "fil_1",
          ...(data === undefined ? {} : { data }),
        },
      },
    },
  });
  const { item, canvas, reported } = await placeCanvas(canvasOf("canvas.png"));
  item.responses = held();
  await item.updateComplete;
  expect(canvas.getAttribute("aria-disabled")).toBe("true");
  canvas.focus();
  await userEvent.keyboard("{ArrowLeft} {Escape}");
  await item.readResponses();
  expect(reported.has("RESPONSE")).toBe(false);

  item.responses = held(file.data);
  await drawable(canvas);
  await userEvent.keyboard(
    "{Shift>}{ArrowLeft}{ArrowLeft}{ArrowLeft}{/Shift} {Escape}",
  );
  const { context } = await imageOf(reported.get("RESPONSE"));
  expect(context?.getImageData(150, 100, 1, 1).data[3]).toBe(255);
});

/** player/rendering#Drawing on an image that does not load */
test("a canvas whose image does not load takes no line", async () => {
  const { item, canvas, reported } = await placeCanvas(canvasOf("missing.png"));
  canvas.focus();
  await userEvent.keyboard(" {Escape}");
  await draw(
    canvas,
    [
      [100, 60],
      [200, 140],
    ],
    "pointer",
  );
  await item.readResponses();
  expect(canvas.getAttribute("aria-disabled")).toBe("true");
  expect(reported.has("RESPONSE")).toBe(false);
});

/** player/rendering#Line still being drawn */
test("a line still being drawn is given when the responses are read", async () => {
  const { item, canvas, reported } = await placeCanvas(canvasOf("canvas.png"));
  let readWhileDrawing: boolean | undefined;
  canvas.addEventListener("pointerup", () => {
    void item.readResponses();
    readWhileDrawing = reported.has("RESPONSE");
  });
  await draw(
    canvas,
    [
      [60, 40],
      [200, 140],
    ],
    "pointer",
  );
  expect(readWhileDrawing).toBe(true);
});

test("a second finger, or another button of the mouse, changes nothing of the line being drawn", async () => {
  const { canvas, reported } = await placeCanvas(canvasOf("canvas.png"));
  const other = (type: string) =>
    canvas.dispatchEvent(
      new PointerEvent(type, {
        pointerId: 77,
        isPrimary: false,
        clientX: canvas.getBoundingClientRect().left + 280,
        clientY: canvas.getBoundingClientRect().top + 10,
      }),
    );
  canvas.addEventListener(
    "pointermove",
    () => {
      for (const type of ["pointerdown", "pointermove", "pointerup"]) {
        other(type);
      }
    },
    { once: true },
  );
  await draw(
    canvas,
    [
      [60, 150],
      [240, 150],
    ],
    "pointer",
  );
  const { context } = await imageOf(reported.get("RESPONSE"));
  const inkAt = (x: number, y: number) =>
    context?.getImageData(x, y, 1, 1).data[3];
  expect(inkAt(230, 150)).toBe(255);
  // Where a line to the second finger would pass.
  expect(context?.getImageData(0, 0, 300, 100).data.some(Boolean)).toBe(false);
});

test("a line on a canvas shown smaller than it is looks as wide as on any other", async () => {
  const { canvas, reported } = await placeCanvas(canvasOf("canvas.png", 20));
  canvas.focus();
  await userEvent.keyboard(" {Escape}");
  const shown = canvas.getBoundingClientRect().width;
  expect(shown).toBeLessThan(3000);
  const { context } = await imageOf(reported.get("RESPONSE"));
  // A point is a dot as wide as a line, 3 CSS pixels, around the centre.
  const beside = Math.floor((1 * 6000) / shown);
  expect(context?.getImageData(3000 + beside, 2000, 1, 1).data[3]).toBe(255);
});

/**
 * player/design-system#Drawing by tapping
 */
test("taps on the canvas without dragging join their points by straight segments", async () => {
  const { item, canvas, reported } = await placeCanvas(canvasOf("canvas.png"));
  await draw(
    canvas,
    [
      [100, 60],
      [200, 140],
    ],
    "tapping",
  );
  await item.readResponses();
  const { context } = await imageOf(reported.get("RESPONSE"));
  expect(context?.getImageData(150, 100, 1, 1).data[3]).toBe(255);
});

test("a line dragged draws its new end at each move, and the canvas whole once it ends; the file the kernel records for it draws nothing again", async () => {
  const { item, component, canvas, reported } = await placeCanvas(
    canvasOf("canvas.png"),
  );
  const clearing = vi.spyOn(CanvasRenderingContext2D.prototype, "clearRect");
  const drawing = vi.spyOn(CanvasRenderingContext2D.prototype, "lineTo");
  onTestFinished(() => {
    clearing.mockRestore();
    drawing.mockRestore();
  });
  let moves = 0;
  canvas.addEventListener("pointermove", () => {
    moves += 1;
  });
  await draw(
    canvas,
    [
      [60, 40],
      [100, 60],
      [200, 140],
      [240, 60],
    ],
    "pointer",
  );
  await component.updateComplete;
  expect(moves).toBeGreaterThanOrEqual(12);
  expect(clearing).toHaveBeenCalledTimes(1);
  // Once as the pointer passes each point, and once as the line ends.
  expect(drawing).toHaveBeenCalled();
  expect(drawing.mock.calls.length).toBeLessThanOrEqual(2 * moves);
  const { file } = await imageOf(reported.get("RESPONSE"));
  const recorded: Readonly<Record<string, QtiValue>> = {
    RESPONSE: { base: { file: { ...file, id: "fil_1" } } },
  };
  item.responses = recorded;
  await item.updateComplete;
  await userEvent.keyboard("{ArrowLeft}");
  await component.updateComplete;
  expect(clearing).toHaveBeenCalledTimes(1);
});

test("a line that ends once the canvas became read-only is recorded", async () => {
  const { item, canvas, reported } = await placeCanvas(canvasOf("canvas.png"));
  canvas.addEventListener(
    "pointermove",
    () => {
      item.readOnly = true;
    },
    { once: true },
  );
  await draw(
    canvas,
    [
      [60, 40],
      [200, 140],
    ],
    "pointer",
  );
  expect((await imageOf(reported.get("RESPONSE"))).file.mime).toBe("image/png");
});

test("the pen shows while the keyboard operates the canvas, and not for a line the pointer draws", async () => {
  const { component, canvas } = await placeCanvas(canvasOf("canvas.png"));
  const pen = () => component.shadowRoot?.querySelector(".pen") ?? null;
  await draw(
    canvas,
    [
      [100, 60],
      [200, 140],
    ],
    "pointer",
  );
  await component.updateComplete;
  expect(pen()).toBeNull();
  await userEvent.keyboard("{ArrowLeft}");
  await component.updateComplete;
  expect(pen()).not.toBeNull();
});

test("read-only, the canvas draws nothing by the pointer, touch, the keyboard, or tapping, and the control that clears it refuses its activation", async () => {
  const first = await placeCanvas(canvasOf("canvas.png"));
  first.canvas.focus();
  await userEvent.keyboard(" {Escape}");
  const drawn = first.reported.get("RESPONSE");
  first.item.remove();
  const responses: Readonly<Record<string, QtiValue>> = {
    RESPONSE: drawn ?? { base: null },
  };
  const { component, canvas, reported } = await placeCanvas(
    canvasOf("canvas.png"),
    { responses, readOnly: true },
  );
  const center = () =>
    canvas.getContext("2d")?.getImageData(150, 100, 1, 1).data[3];
  await expect.poll(center).toBe(255);
  const controls = [
    ...(component.shadowRoot?.querySelectorAll("button") ?? []),
  ];
  expect(controls).toHaveLength(2);
  const clear = controls.find(
    (button) => button.textContent.trim() === "Clear",
  );
  if (!clear) {
    throw new Error("the interaction offers no control that clears");
  }
  for (const modality of MODALITIES) {
    await draw(
      canvas,
      [
        [100, 60],
        [200, 140],
      ],
      modality,
    );
    await activate(clear, modality);
  }
  expect(canvas.getContext("2d")?.getImageData(125, 80, 1, 1).data[3]).toBe(0);
  expect(center()).toBe(255);
  for (const control of controls) {
    expect(control.getAttribute("aria-disabled")).toBe("true");
  }
  expect(component.response).toEqual(drawn);
  expect(reported).toEqual(new Map());
});

test("a canvas given as a picture is named by the alternative text of its img, and described by its prompt and its keys", async () => {
  const { canvas, component } = await placeCanvas(
    itemMarkup(
      '<qti-drawing-interaction response-identifier="RESPONSE"><qti-prompt>Draw the path of a ball.</qti-prompt><picture><source srcset="/missing.webp" type="image/webp"/><img src="/canvas.png" alt="A blank canvas" width="300" height="200"/></picture></qti-drawing-interaction>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>',
    ),
  );
  expect(canvas.getAttribute("aria-label")).toBe("A blank canvas");
  expect(canvas.getAttribute("aria-describedby")).toBe("prompt keys");
  expect(component.shadowRoot?.querySelector("#keys")?.textContent).toBe(
    ENGLISH.strings.drawing.keys,
  );
});

test("a canvas whose image is an SVG object is drawn from that image", async () => {
  // The gallery's crater map, served with the page: an SVG of 400 by 300,
  // filled with rgb(181, 80, 44) where no crater is.
  const map = new URL("/gallery/images/crater-map.svg", location.origin);
  const { canvas } = await placeCanvas(
    itemMarkup(
      `<qti-drawing-interaction response-identifier="RESPONSE"><qti-prompt>Draw the rover's path.</qti-prompt><object data="${map.href}" type="image/svg+xml" width="400" height="300">A map of Mars</object></qti-drawing-interaction>`,
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>',
    ),
  );
  await expect
    .poll(() => [
      ...(canvas.getContext("2d")?.getImageData(380, 280, 1, 1).data ?? []),
    ])
    .toEqual([181, 80, 44, 255]);
});

test("a canvas, and a recorded drawing, that cannot be loaded are each reported as an unloadable image", async () => {
  const reported: Error[] = [];
  const report = (event: RenderingFailedEvent) => {
    reported.push(event.error);
  };
  // The canvas may fail before the item renderer is placed in the page.
  document.body.addEventListener(RenderingFailedEvent.type, report);
  try {
    const { item, component } = await placeCanvas(canvasOf("missing.png"));
    item.responses = {
      ["RESPONSE" as ResponseId]: {
        base: { file: { mime: "image/png", data: btoa("not a PNG") } },
      },
    };
    await component.updateComplete;
    await expect
      .poll(() => reported.map((error) => error.message).sort())
      .toEqual([
        `the canvas ${location.origin}/test/images/missing.png cannot be loaded`,
        "the drawing the response holds cannot be shown",
      ]);
    expect(
      reported.every((error) => error instanceof UnloadableImageError),
    ).toBe(true);
  } finally {
    document.body.removeEventListener(RenderingFailedEvent.type, report);
  }
});

test("the image of a canvas that did not load is asked for again at the host's word", async () => {
  const { item, canvas } = await placeCanvas(canvasOf("missing.png"));
  let failures = 0;
  item.addEventListener(RenderingFailedEvent.type, () => {
    failures += 1;
  });
  // Each time is one failure, and while the image loads it is not asked for.
  await expect
    .poll(() => {
      item.loadAgain();
      return failures;
    })
    .toBeGreaterThan(1);
  expect(canvas.getAttribute("aria-disabled")).toBe("true");
});
