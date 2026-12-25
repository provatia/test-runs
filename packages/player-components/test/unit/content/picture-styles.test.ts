/** The pictures of the content, and what is drawn on them, on a dark page. */
import type { QtiValue } from "@provatia/kernel-client";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { type ActiveSupports, NO_SUPPORTS } from "../../../src/index.ts";
import { bodyRoot, partOf, placeInteraction } from "../../placed-item.ts";
import { turnedOn } from "../../supports.ts";

/** A transparent picture. */
const PICTURE =
  '<img src="/test/images/canvas.png" alt="An orbit" width="300" height="200"/>';

/** How a page is dark: its name, the variant, and the supports turned on. */
type Dark = readonly [string, "dark" | "light", ActiveSupports];

/** What makes the page around a picture dark. */
const DARK: readonly Dark[] = [
  ["the dark variant", "dark", NO_SUPPORTS],
  [
    "the colours of the candidate",
    "light",
    turnedOn(
      ["text-appearance"],
      "<text-appearance><font-color>#FFFF00</font-color><background-color>#000080</background-color></text-appearance>",
    ),
  ],
];

/** The contrast of the colour `rgb(…)` with white (WCAG 2.2). */
function contrastWithWhite(color: string): number {
  const [red = 0, green = 0, blue = 0] = [...color.matchAll(/\d+/g)].map(
    ([channel]) => {
      const part = Number(channel) / 255;
      return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
    },
  );
  return 1.05 / (0.2126 * red + 0.7152 * green + 0.0722 * blue + 0.05);
}

/** The colour of `canvas` in its middle. */
function middleOf(canvas: HTMLCanvasElement): string {
  const { width, height } = canvas;
  const [red, green, blue, alpha] =
    canvas.getContext("2d")?.getImageData(width / 2, height / 2, 1, 1).data ??
    [];
  return `rgb(${[red, green, blue].join(", ")}${alpha === 255 ? "" : ", 0"})`;
}

/** A canvas as large as the picture, holding what `draw` draws. */
function canvasOf(draw: (context: CanvasRenderingContext2D) => void) {
  const canvas = document.createElement("canvas");
  canvas.width = 300;
  canvas.height = 200;
  const context = canvas.getContext("2d");
  if (context === null) {
    throw new Error("the browser draws on no canvas");
  }
  draw(context);
  return canvas;
}

/** A drawing interaction in a dark page, with `responses`, and its canvas. */
async function placeDrawing(
  [, variant, supports]: Dark,
  responses: Readonly<Record<string, QtiValue>> = {},
) {
  const { item, component, reported } = await placeInteraction(
    itemMarkup(
      `<qti-drawing-interaction response-identifier="RESPONSE">${PICTURE}</qti-drawing-interaction>`,
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>',
    ),
    "provatia-drawing-interaction",
    { base: location.origin, responses, supports },
  );
  item.setAttribute("data-provatia-variant", variant);
  const canvas = partOf(component, "canvas", "canvas") as HTMLCanvasElement;
  await expect.poll(() => canvas.getAttribute("aria-disabled")).toBeNull();
  return { canvas, reported };
}

/**
 * player/design-system#Picture on a dark page
 */
test.each(DARK)(
  "in %s a picture stands on white, wherever the content shows it, and as it is dragged",
  async (_, variant, supports) => {
    const { item, component } = await placeInteraction(
      itemMarkup(
        `<p>${PICTURE}</p><qti-choice-interaction response-identifier="CHOICE" max-choices="1"><qti-simple-choice identifier="A">${PICTURE}</qti-simple-choice></qti-choice-interaction><qti-graphic-gap-match-interaction response-identifier="GAP">${PICTURE}<qti-gap-img identifier="IMG" match-max="1">${PICTURE}</qti-gap-img><qti-associable-hotspot identifier="H" match-max="1" shape="circle" coords="50,50,20"/></qti-graphic-gap-match-interaction>`,
        '<qti-response-declaration identifier="CHOICE" cardinality="single" base-type="identifier"/><qti-response-declaration identifier="GAP" cardinality="multiple" base-type="directedPair"/>',
      ),
      "provatia-graphic-gap-match-interaction",
      { base: location.origin, supports },
    );
    item.setAttribute("data-provatia-variant", variant);
    const choice = partOf(component, '[data-choice-identifier="IMG"]', "image");
    const { left, top } = choice.getBoundingClientRect();
    choice.dispatchEvent(
      new PointerEvent("pointerdown", {
        bubbles: true,
        pointerId: 1,
        pointerType: "mouse",
        isPrimary: true,
        buttons: 1,
        clientX: left + 2,
        clientY: top + 2,
      }),
    );
    const pictures = [
      ...bodyRoot(item).querySelectorAll("img"),
      partOf(component, ".drag-preview img", "copy of the image"),
    ];
    expect(pictures).toHaveLength(5);
    for (const picture of pictures) {
      const { backgroundColor, color, colorScheme } = getComputedStyle(picture);
      expect(backgroundColor).toBe("rgb(255, 255, 255)");
      // A drawing that adapts itself to a dark page is drawn as on a light one.
      expect(colorScheme).toBe("light");
      // The text in the place of a picture that did not load.
      expect(contrastWithWhite(color)).toBeGreaterThan(7);
    }
    choice.dispatchEvent(
      new PointerEvent("pointercancel", { bubbles: true, pointerId: 1 }),
    );
  },
);

test("a stylesheet of the item that gives its pictures a ground keeps it", async () => {
  const { item } = await placeInteraction(
    itemMarkup(
      `<p>${PICTURE}</p><qti-text-entry-interaction response-identifier="RESPONSE"/>`,
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
    ),
    "provatia-text-entry-interaction",
    { base: location.origin },
  );
  const own = document.createElement("style");
  own.textContent = "img { background: rgb(10, 12, 32); }";
  bodyRoot(item).prepend(own);
  const picture = bodyRoot(item).querySelector("img");
  expect(picture && getComputedStyle(picture).backgroundColor).toBe(
    "rgb(10, 12, 32)",
  );
});

/**
 * player/design-system#Line drawn on a dark page
 */
test.each(DARK)(
  "in %s a line the candidate draws is dark on the white of its picture, and in the response",
  async (...dark) => {
    const { canvas, reported } = await placeDrawing(dark);
    canvas.focus();
    // A dot in the middle.
    await userEvent.keyboard(" {Escape}");
    const drawn = middleOf(canvas);
    expect(contrastWithWhite(drawn)).toBeGreaterThan(7);
    expect(getComputedStyle(canvas).backgroundColor).toBe("rgb(255, 255, 255)");

    const { base } = reported.get("RESPONSE") as {
      base: { file: { mime: string; data: string } };
    };
    const recorded = new Image();
    recorded.src = `data:${base.file.mime};base64,${base.file.data}`;
    await recorded.decode();
    expect(
      middleOf(canvasOf((context) => context.drawImage(recorded, 0, 0))),
    ).toBe(drawn);
  },
);

/** player/shell#Drawing in review */
test.each(DARK)(
  "in %s a drawing recorded before shows as it was recorded",
  async (...dark) => {
    const [, data = ""] = canvasOf((context) => {
      context.fillStyle = "rgb(243, 242, 239)";
      context.fillRect(0, 0, 300, 200);
    })
      .toDataURL("image/png")
      .split(",");
    const { canvas } = await placeDrawing(dark, {
      RESPONSE: { base: { file: { mime: "image/png", data } } },
    });
    await expect.poll(() => middleOf(canvas)).toBe("rgb(243, 242, 239)");
  },
);

/** player/design-system#Marks on a white picture */
test.each<Dark>([...DARK, ["the light variant", "light", NO_SUPPORTS]])(
  "in %s each mark on a picture stands out from white",
  async (_, variant, supports) => {
    const hotspots = ["A", "B"]
      .map(
        (name, index) =>
          `<qti-associable-hotspot identifier="${name}" match-max="1" shape="circle" coords="${String(60 + 100 * index)},100,20"/>`,
      )
      .join("");
    const responses: Readonly<Record<string, QtiValue>> = {
      PAIR: { list: { pair: [["A", "B"]] } },
      POINT: { base: { point: [60, 100] } },
      ORDER: { list: { identifier: ["A"] } },
    };
    const { item } = await placeInteraction(
      itemMarkup(
        `<qti-hotspot-interaction response-identifier="HOTSPOT" max-choices="1">${PICTURE}<qti-hotspot-choice identifier="A" shape="circle" coords="60,100,20"/></qti-hotspot-interaction><qti-graphic-associate-interaction response-identifier="PAIR" max-associations="1">${PICTURE}${hotspots}</qti-graphic-associate-interaction><qti-select-point-interaction response-identifier="POINT" max-choices="1">${PICTURE}</qti-select-point-interaction><qti-graphic-order-interaction response-identifier="ORDER">${PICTURE}<qti-hotspot-choice identifier="A" shape="circle" coords="60,100,20"/></qti-graphic-order-interaction>`,
        '<qti-response-declaration identifier="HOTSPOT" cardinality="single" base-type="identifier"/><qti-response-declaration identifier="PAIR" cardinality="multiple" base-type="pair"/><qti-response-declaration identifier="POINT" cardinality="single" base-type="point"/><qti-response-declaration identifier="ORDER" cardinality="ordered" base-type="identifier"/>',
      ),
      "provatia-hotspot-interaction",
      { base: location.origin, responses, supports },
    );
    item.setAttribute("data-provatia-variant", variant);
    const marks = () =>
      [
        "provatia-hotspot-interaction",
        "provatia-graphic-associate-interaction",
        "provatia-select-point-interaction",
        "provatia-graphic-order-interaction",
      ].flatMap((name) => [
        ...(bodyRoot(item)
          .querySelector(name)
          ?.shadowRoot?.querySelectorAll(
            ".hotspot, .association, .mark, .place",
          ) ?? []),
      ]);
    await expect
      .poll(() => marks().map((mark) => mark.getAttribute("class")))
      .toEqual([
        "hotspot",
        "association",
        "hotspot",
        "hotspot",
        "mark",
        "hotspot",
        "place",
      ]);
    for (const mark of marks()) {
      const colors = [mark, ...mark.querySelectorAll("*")]
        .filter((shape) => shape.checkVisibility())
        .flatMap((shape) => {
          const { stroke, fill } = getComputedStyle(shape);
          return [stroke, fill];
        })
        .filter((color) => color.startsWith("rgb("));
      expect(Math.max(...colors.map(contrastWithWhite))).toBeGreaterThan(3);
    }
  },
);
