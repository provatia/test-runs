import { expect, test } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import { handleOf, partOf, placeInteraction } from "../../placed-item.ts";
import { standInImages } from "../../stand-in-images.ts";

/** A gap match of one moon. */
const MOON = itemMarkup(
  '<qti-gap-match-interaction response-identifier="RESPONSE"><qti-gap-text identifier="G1" match-max="1">Deimos</qti-gap-text><p>The larger moon is <qti-gap identifier="GAP1"/>.</p></qti-gap-match-interaction>',
  '<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="directedPair"/>',
);

/** A graphic gap match of a planet image, a planet name, and an orbit. */
const ORBIT = itemMarkup(
  '<qti-graphic-gap-match-interaction response-identifier="RESPONSE"><img src="/orbits.svg" alt="Three empty orbits" width="400" height="200"/><qti-gap-img identifier="IMG1" match-max="1"><img src="/saturn.svg" alt="A planet with rings" width="60" height="40"/></qti-gap-img><qti-gap-text identifier="TXT1" match-max="1">Mars</qti-gap-text><qti-associable-hotspot identifier="H1" shape="circle" coords="140,100,30" hotspot-label="Inner orbit" match-max="1"/></qti-graphic-gap-match-interaction>',
  '<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="directedPair"/>',
);

/** An order of two planets. */
const PLANETS = itemMarkup(
  '<qti-order-interaction response-identifier="RESPONSE"><qti-simple-choice identifier="A">Earth</qti-simple-choice><qti-simple-choice identifier="B">Mars</qti-simple-choice></qti-order-interaction>',
  '<qti-response-declaration identifier="RESPONSE" cardinality="ordered" base-type="identifier"/>',
);

/**
 * The nodes `node` shows, in the order of the tree: its children, and in
 * place of a slot the content assigned to it.
 */
function* shownIn(node: Node): Generator<Node> {
  const children =
    node instanceof HTMLSlotElement
      ? node.assignedNodes({ flatten: true })
      : [...node.childNodes];
  for (const child of children) {
    yield child;
    yield* shownIn(child);
  }
}

/** The label of `box`: the first text or image it shows. */
function labelOf(box: Element): Text | Element {
  for (const node of shownIn(box)) {
    if (
      (node instanceof Text && node.data.trim() !== "") ||
      node instanceof HTMLImageElement
    ) {
      return node;
    }
  }
  throw new Error("the box shows no label");
}

/** The box of `node` in the viewport. */
function rectOf(node: Text | Element): DOMRect {
  if (node instanceof Element) {
    return node.getBoundingClientRect();
  }
  const range = document.createRange();
  range.selectNodeContents(node);
  return range.getBoundingClientRect();
}

/** The grip of `box`; throws where it shows none. */
function gripOf(box: Element): Element {
  const grip = box.querySelector(".grip");
  if (grip === null) {
    throw new Error("the box shows no grip");
  }
  return grip;
}

/** The size of `box`, and where its grip and its label lie in it. */
function layoutOf(box: Element) {
  const outer = box.getBoundingClientRect();
  const at = (inner: DOMRect) => ({
    left: inner.left - outer.left,
    top: inner.top - outer.top,
    width: inner.width,
    height: inner.height,
  });
  return {
    width: outer.width,
    height: outer.height,
    grip: at(gripOf(box).getBoundingClientRect()),
    label: at(rectOf(labelOf(box))),
  };
}

/**
 * Presses a mouse on `handle`, of the element `dragged` of `component`,
 * and returns the copy of `dragged` that follows the pointer, and the end
 * of the drag.
 */
function startDrag(component: HTMLElement, handle: Element) {
  const box = handle.getBoundingClientRect();
  const init = {
    bubbles: true,
    pointerId: 1,
    pointerType: "mouse",
    isPrimary: true,
    clientX: box.left + 2,
    clientY: box.top + 2,
  };
  handle.dispatchEvent(
    new PointerEvent("pointerdown", { ...init, buttons: 1 }),
  );
  return {
    copy: partOf(
      component,
      ".drag-preview foreignObject > *",
      "copy of the dragged element",
    ),
    end: () => {
      handle.dispatchEvent(new PointerEvent("pointercancel", init));
    },
  };
}

test.each([
  ["gap match", MOON, "provatia-gap-match-interaction", "G1"],
  [
    "graphic gap match, a text",
    ORBIT,
    "provatia-graphic-gap-match-interaction",
    "TXT1",
  ],
  [
    "graphic gap match, an image",
    ORBIT,
    "provatia-graphic-gap-match-interaction",
    "IMG1",
  ],
  ["order", PLANETS, "provatia-order-interaction", "A"],
] as const)(
  "the copy of a choice dragged in a %s lays out its grip and its label as the choice does",
  async (_, markup, tag, identifier) => {
    const { component } = await placeInteraction(markup, tag);
    if (tag === "provatia-graphic-gap-match-interaction") {
      await standInImages(component);
    }
    const choice = partOf(
      component,
      `[data-choice-identifier="${identifier}"]`,
      identifier,
    );
    const handle =
      tag === "provatia-order-interaction" ? handleOf(choice) : choice;
    const { copy, end } = startDrag(component, handle);
    expect(layoutOf(copy)).toEqual(layoutOf(choice));
    end();
  },
);

/** player/accessibility#Magnification */
test("the copy of a choice dragged lies on the choice, at its size, while all content is magnified", async () => {
  const { item, component } = await placeInteraction(
    MOON,
    "provatia-gap-match-interaction",
  );
  item.style.zoom = "2";
  const choice = partOf(component, '[data-choice-identifier="G1"]', "G1");
  const { copy, end } = startDrag(component, choice);
  const { x, y, width, height } = choice.getBoundingClientRect();
  const shown = copy.getBoundingClientRect();
  end();
  expect(shown.width).toBeCloseTo(width, 0);
  expect(shown.height).toBeCloseTo(height, 0);
  expect(shown.x).toBeCloseTo(x, 0);
  expect(shown.y).toBeCloseTo(y, 0);
});
