import { fileValue } from "@provatia/attempt-controller";
import type { FileId, QtiValue, ResponseId } from "@provatia/kernel-client";
import { draw, MODALITIES } from "@provatia/player-testing/modalities";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import {
  type ProvatiaItem,
  RenderingFailedEvent,
  RetrieveFileEvent,
  UnloadableImageError,
} from "../../../src/index.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { partOf, placeInteraction, type Placement } from "../../placed-item.ts";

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

/**
 * How opaque `canvas` is at `x`, `y`: 255 on a line, whose edge WebKit draws a
 * little lighter, and 0 beside it.
 */
function alphaAt(
  canvas: HTMLCanvasElement | undefined,
  x: number,
  y: number,
): number {
  const [, , , alpha = 0] =
    canvas?.getContext("2d")?.getImageData(x, y, 1, 1).data ?? [];
  return Math.round(alpha / 255) * 255;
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
    "{Shift>}{ArrowLeft}{/Shift} {Shift>}{ArrowRight}{ArrowRight}{/Shift}{Enter}{Escape}",
  );
  const { file, image, context } = await imageOf(reported.get("RESPONSE"));
  expect(file.mime).toBe("image/png");
  expect([image.naturalWidth, image.naturalHeight]).toEqual([300, 200]);
  expect(alphaAt(context?.canvas, 150, 100)).toBe(255);
  expect(context?.getImageData(150, 50, 1, 1).data[3]).toBe(0);
});

test("a canvas whose image is a JPEG records a JPEG", async () => {
  const { canvas, reported } = await placeCanvas(canvasOf("canvas.jpg"));
  canvas.focus();
  await userEvent.keyboard(" {Escape}");
  expect(
    (reported.get("RESPONSE") as { base: { file: { mime: string } } }).base.file
      .mime,
  ).toBe("image/jpeg");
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
test("a drawing cleared is brought back by the control that cleared it, until the candidate draws anew", async () => {
  const { component, canvas, reported } = await placeCanvas(
    canvasOf("canvas.png"),
  );
  canvas.focus();
  // A line that has ended, and one that has not, nor been recorded.
  await userEvent.keyboard(" {Escape}{Shift>}{ArrowLeft}{/Shift} ");
  const control = partOf(component, ".clear", "control that clears");
  const drawn = () => [140, 150].map((x) => alphaAt(canvas, x, 100));
  await userEvent.click(control);
  await component.updateComplete;
  expect(reported.get("RESPONSE")).toEqual({ base: null });
  expect(drawn()).toEqual([0, 0]);

  // By a key, since a press of the pointer gives a button no focus in Safari;
  // Shift ends what is left out as the second of two presses.
  control.focus();
  await userEvent.keyboard("{Shift}{Enter}");
  await drawable(canvas);
  expect(drawn()).toEqual([255, 255]);
  const { context } = await imageOf(reported.get("RESPONSE"));
  expect([140, 150].map((x) => alphaAt(context?.canvas, x, 100))).toEqual([
    255, 255,
  ]);
  expect(component.shadowRoot?.activeElement).toBe(control);

  await userEvent.click(control);
  canvas.focus();
  await userEvent.keyboard(" {Escape}");
  await component.updateComplete;
  expect(control.textContent.trim()).toBe(ENGLISH.strings.answer.clear);
});

/** A response that holds a drawing as the kernel gives it, by its identifier. */
function heldDrawing(): Readonly<Record<ResponseId, QtiValue>> {
  return {
    ["RESPONSE" as ResponseId]: {
      base: { file: { mime: "image/png", id: "fil_1" } },
    },
  };
}

/** A PNG file of 300 by 200 pixels with a point at its centre. */
async function pointAtCentre(): Promise<Blob> {
  const canvas = document.createElement("canvas");
  canvas.width = 300;
  canvas.height = 200;
  canvas.getContext("2d")?.fillRect(145, 95, 10, 10);
  return new Promise((resolve) => {
    canvas.toBlob((file) => resolve(file ?? new Blob()), "image/png");
  });
}

/**
 * Has the host of `item` answer each request for the bytes of a file with
 * what `answer` gives, and returns the files asked for.
 */
function answerFiles(
  item: ProvatiaItem,
  answer: () => Promise<Blob>,
): FileId[] {
  const asked: FileId[] = [];
  item.addEventListener(RetrieveFileEvent.type, (event) => {
    asked.push(event.file);
    event.bytes = answer();
  });
  return asked;
}

/** Whether something is drawn at the centre of `canvas`. */
function isDrawnAtCentre(canvas: HTMLCanvasElement): boolean {
  return alphaAt(canvas, 150, 100) === 255;
}

/** player/rendering#Line drawn by a swipe */
test("the last line is taken back by itself, and with the only one the answer", async () => {
  const { component, canvas, reported } = await placeCanvas(
    canvasOf("canvas.png"),
  );
  const takeBack = partOf(component, ".take-back", "control of the last line");
  expect(takeBack.getAttribute("aria-disabled")).toBe("true");
  for (const y of [40, 100]) {
    await draw(
      canvas,
      [
        [100, y],
        [200, y],
      ],
      "touch",
    );
  }
  canvas.focus();
  // A line of points that has not ended is the last.
  await userEvent.keyboard("{Shift>}{ArrowDown}{ArrowDown}{/Shift} ");
  const drawn = (from: HTMLCanvasElement | undefined) =>
    [40, 100, 120].map((y) => alphaAt(from, 150, y));
  expect(drawn(canvas)).toEqual([255, 255, 255]);
  takeBack.focus();
  await userEvent.keyboard("{Enter}");
  expect(drawn(canvas)).toEqual([255, 255, 0]);
  await userEvent.keyboard("{Enter}");
  expect(drawn(canvas)).toEqual([255, 0, 0]);
  const { context } = await imageOf(reported.get("RESPONSE"));
  expect(drawn(context?.canvas)).toEqual([255, 0, 0]);
  await expect
    .poll(() => component.shadowRoot?.querySelector(".told")?.textContent)
    .toBe(ENGLISH.strings.drawing.takenBack);
  await userEvent.keyboard("{Enter}");
  await component.updateComplete;
  expect(drawn(canvas)).toEqual([0, 0, 0]);
  expect(reported.get("RESPONSE")).toEqual({ base: null });
  expect(takeBack.getAttribute("aria-disabled")).toBe("true");
  expect(component.shadowRoot?.activeElement).toBe(takeBack);
});

test("the last line drawn over a drawing of before is taken back, and the drawing stays", async () => {
  const { component, canvas, reported } = await placeCanvas(
    canvasOf("canvas.png"),
    {
      responses: {
        ["RESPONSE" as ResponseId]: await fileValue(await pointAtCentre()),
      },
    },
  );
  await expect.poll(() => isDrawnAtCentre(canvas)).toBe(true);
  await draw(
    canvas,
    [
      [100, 40],
      [200, 40],
    ],
    "pointer",
  );
  await userEvent.click(
    partOf(component, ".take-back", "control of the last line"),
  );
  const { context } = await imageOf(reported.get("RESPONSE"));
  expect([40, 100].map((y) => alphaAt(context?.canvas, 150, y))).toEqual([
    0, 255,
  ]);
});

/** What `component` says of a drawing that the canvas does not show, if it does. */
function saidOf(component: Element): string {
  return ["status", "alert"]
    .map((role) => component.shadowRoot?.querySelector(`[role="${role}"] `))
    .map((element) => element?.textContent.replace(/\s+/g, " ").trim() ?? "")
    .join("");
}

/** player/rendering#Drawing on its way */
/** player/rendering#Drawing over a file still to come */
test("a drawing the response names alone is asked of the host once, takes no line until it shows, which would be recorded without it, and takes one over it then", async () => {
  const { item, component, canvas, reported } = await placeCanvas(
    canvasOf("canvas.png"),
  );
  const coming = Promise.withResolvers<Blob>();
  const asked = answerFiles(item, () => coming.promise);
  item.responses = heldDrawing();
  await component.updateComplete;
  const { loading } = ENGLISH.strings.drawing;
  await expect.poll(() => saidOf(component)).toBe(loading);
  expect(component.shadowRoot?.querySelector(".clear")).toBeNull();
  expect(canvas.getAttribute("aria-disabled")).toBe("true");
  canvas.focus();
  await userEvent.keyboard("{ArrowLeft} {Escape}");
  await item.readResponses();
  expect(reported.has("RESPONSE")).toBe(false);

  // The same file, as the item retrieved again for new asset URLs gives it.
  item.responses = heldDrawing();
  await item.updateComplete;
  coming.resolve(await pointAtCentre());
  await drawable(canvas);
  expect(saidOf(component)).toBe("");
  expect(isDrawnAtCentre(canvas)).toBe(true);
  item.responses = heldDrawing();
  await item.updateComplete;
  expect(asked).toEqual(["fil_1"]);

  await userEvent.keyboard(
    "{Shift>}{ArrowLeft}{ArrowLeft}{ArrowLeft}{/Shift} {Escape}",
  );
  const { context } = await imageOf(reported.get("RESPONSE"));
  expect(alphaAt(context?.canvas, 150, 100)).toBe(255);
});

/** player/rendering#Drawing of another page */
test("a drawing that another page recorded takes the place of the lines drawn here, and so does none", async () => {
  const { item, component, canvas, reported } = await placeCanvas(
    canvasOf("canvas.png"),
  );
  answerFiles(item, pointAtCentre);
  canvas.focus();
  // A point 30 to the left of the centre.
  await userEvent.keyboard(
    "{Shift>}{ArrowLeft}{ArrowLeft}{ArrowLeft}{/Shift} {Escape}",
  );
  expect(alphaAt(canvas, 120, 100)).toBe(255);
  item.responses = heldDrawing();
  await expect.poll(() => alphaAt(canvas, 150, 100)).toBe(255);
  expect(alphaAt(canvas, 120, 100)).toBe(0);

  await userEvent.keyboard(
    "{Shift>}{ArrowLeft}{ArrowLeft}{ArrowLeft}{/Shift} {Escape}",
  );
  const { context } = await imageOf(reported.get("RESPONSE"));
  expect([90, 120, 150].map((x) => alphaAt(context?.canvas, x, 100))).toEqual([
    255, 0, 255,
  ]);

  item.responses = { ["RESPONSE" as ResponseId]: { base: null } };
  await item.updateComplete;
  await component.updateComplete;
  expect([90, 120, 150].map((x) => alphaAt(canvas, x, 100))).toEqual([0, 0, 0]);
});

/** player/rendering#Line under way as another page records */
test("a line still under way as another page's drawing comes is kept, and recorded", async () => {
  const { item, component, canvas, reported } = await placeCanvas(
    canvasOf("canvas.png"),
  );
  answerFiles(item, pointAtCentre);
  canvas.focus();
  await userEvent.keyboard(
    "{Shift>}{ArrowLeft}{ArrowLeft}{ArrowLeft}{/Shift} ",
  );
  item.responses = heldDrawing();
  await item.updateComplete;
  await component.updateComplete;
  await userEvent.keyboard("{Escape}");
  const { context } = await imageOf(reported.get("RESPONSE"));
  expect([120, 150].map((x) => alphaAt(context?.canvas, x, 100))).toEqual([
    255, 0,
  ]);
});

/** player/rendering#Drawing asked for again */
test.each([
  {
    failure: "that no host gives",
    answer: undefined,
  },
  {
    failure: "whose file is refused",
    answer: () => Promise.reject(new TypeError("Failed to fetch")),
  },
  {
    failure: "whose file is no image",
    answer: () => Promise.resolve(new Blob(["no image"])),
  },
])(
  "a drawing $failure is said to be missing, by the interaction and to the host, and shows once it is asked for again",
  async ({ answer }) => {
    const { item, component, canvas } = await placeCanvas(
      canvasOf("canvas.png"),
    );
    const failures: Error[] = [];
    item.addEventListener(RenderingFailedEvent.type, ({ error }) => {
      failures.push(error);
    });
    let isThere = false;
    if (answer !== undefined) {
      answerFiles(item, () => (isThere ? pointAtCentre() : answer()));
    }
    item.responses = heldDrawing();
    const { unloaded, retry } = ENGLISH.strings.item;
    await expect.poll(() => saidOf(component)).toContain(unloaded);
    expect(failures).toEqual([expect.any(UnloadableImageError)]);
    expect(canvas.getAttribute("aria-disabled")).toBe("true");

    isThere = true;
    if (answer === undefined) {
      answerFiles(item, pointAtCentre);
    }
    const again = partOf(
      component,
      '[role="alert"] button',
      "way to try again",
    );
    expect(again.textContent.trim()).toBe(retry);
    again.focus();
    await userEvent.keyboard("{Enter}");
    await expect.poll(() => isDrawnAtCentre(canvas)).toBe(true);
    expect(saidOf(component)).toBe("");
    expect(component.shadowRoot?.activeElement).toBe(canvas);
  },
);

test("a drawing that did not come is asked for again as the connection is back", async () => {
  const { item, component, canvas } = await placeCanvas(canvasOf("canvas.png"));
  let isOffline = true;
  answerFiles(item, () =>
    isOffline ? Promise.reject(new TypeError("offline")) : pointAtCentre(),
  );
  item.responses = heldDrawing();
  await expect.poll(() => saidOf(component)).not.toBe("");
  isOffline = false;
  item.loadAgain();
  await expect.poll(() => isDrawnAtCentre(canvas)).toBe(true);
});

/** player/rendering#Drawing given up */
test("a drawing that does not come is cleared to draw anew, and not brought back", async () => {
  const { item, component, canvas, reported } = await placeCanvas(
    canvasOf("canvas.png"),
  );
  answerFiles(item, () => Promise.reject(new TypeError("gone")));
  item.responses = heldDrawing();
  await expect
    .poll(() => saidOf(component))
    .toContain(ENGLISH.strings.item.unloaded);
  const clear = partOf(component, ".clear", "control that clears");
  await userEvent.click(clear);
  expect(reported.get("RESPONSE")).toEqual({ base: null });
  await expect.poll(() => component.shadowRoot?.activeElement).toBe(canvas);
  expect(component.shadowRoot?.querySelector('[role="alert"]')).toBeNull();
  expect(clear.checkVisibility({ visibilityProperty: true })).toBe(false);
  // A press at once would be the second of the one that cleared it.
  await userEvent.keyboard("{ArrowLeft}{ArrowRight} {Escape}");
  const { context } = await imageOf(reported.get("RESPONSE"));
  expect(alphaAt(context?.canvas, 150, 100)).toBe(255);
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
  expect(alphaAt(context?.canvas, 150, 100)).toBe(255);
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

/** player/rendering#Line drawn as the time ends */
test("a line under way as the canvas becomes read-only is recorded as far as it was drawn, and goes no further", async () => {
  const { item, canvas, reported } = await placeCanvas(canvasOf("canvas.png"));
  // Heard at the window, once the canvas has drawn as far as this.
  const close = () => {
    item.readOnly ||= alphaAt(canvas, 75, 100) === 255;
  };
  window.addEventListener("pointermove", close);
  onTestFinished(() => {
    window.removeEventListener("pointermove", close);
  });
  await draw(
    canvas,
    [
      [50, 100],
      [100, 100],
      [200, 100],
    ],
    "pointer",
  );
  const drawn = (from: HTMLCanvasElement | undefined) =>
    [75, 150].map((x) => alphaAt(from, x, 100));
  expect(drawn(canvas)).toEqual([255, 0]);
  const { context } = await imageOf(reported.get("RESPONSE"));
  expect(drawn(context?.canvas)).toEqual([255, 0]);
  // The kernel has refused it as late, and holds the drawing of before.
  item.responses = {
    ["RESPONSE" as ResponseId]: await fileValue(await pointAtCentre()),
  };
  await expect.poll(() => drawn(canvas)).toEqual([0, 255]);
});

test("a press lifted once the canvas became read-only adds no point", async () => {
  const { item, canvas, reported } = await placeCanvas(canvasOf("canvas.png"));
  canvas.addEventListener(
    "pointerdown",
    () => {
      item.readOnly = true;
    },
    { once: true },
  );
  await userEvent.click(canvas, { delay: 50 });
  await item.readResponses();
  expect(reported).toEqual(new Map());
});

test("read-only, the canvas draws nothing by the pointer, touch, the keyboard, or tapping, and nothing ends its line or clears it", async () => {
  const drawn = await fileValue(await pointAtCentre());
  const { component, canvas, reported } = await placeCanvas(
    canvasOf("canvas.png"),
    { responses: { ["RESPONSE" as ResponseId]: drawn }, readOnly: true },
  );
  await expect.poll(() => isDrawnAtCentre(canvas)).toBe(true);
  for (const modality of MODALITIES) {
    await draw(
      canvas,
      [
        [100, 60],
        [200, 140],
      ],
      modality,
    );
  }
  expect(alphaAt(canvas, 125, 80)).toBe(0);
  expect(isDrawnAtCentre(canvas)).toBe(true);
  expect(
    [...(component.shadowRoot?.querySelectorAll("button") ?? [])].map(
      (button) => button.getAttribute("aria-disabled"),
    ),
  ).toEqual(["true", "true"]);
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
  expect(component.shadowRoot?.querySelector("#keys")?.textContent.trim()).toBe(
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

/** player/rendering#Drawing under a policy of the page */
test("a drawing shows on a page whose content security policy allows images of its own origin alone", async () => {
  // It stays in force, so this test is the file's last.
  const policy = document.createElement("meta");
  policy.httpEquiv = "Content-Security-Policy";
  policy.content = "img-src 'self'";
  document.head.append(policy);
  const { item, canvas } = await placeCanvas(canvasOf("canvas.png"));
  answerFiles(item, pointAtCentre);
  item.responses = heldDrawing();
  await expect.poll(() => isDrawnAtCentre(canvas)).toBe(true);
});
