import { chromiumProtocol } from "@provatia/browser-testing/chromium-protocol";
import {
  drag,
  MODALITIES,
  moveCursor,
  tapAt,
} from "@provatia/player-testing/modalities";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { toWholePixel } from "../../mouse.ts";
import {
  bodyRoot,
  placeInteraction,
  type Placement,
} from "../../placed-item.ts";
import { standInImages } from "../../stand-in-images.ts";
import { resizeViewport } from "../../viewport.ts";

/**
 * A position object stage whose image declares no size, with a rover of
 * 40 by 40 units, recording the point under `centerPoint` if given.
 */
function landing(centerPoint?: string): string {
  const anchor =
    centerPoint === undefined ? "" : ` center-point="${centerPoint}"`;
  return itemMarkup(
    `<qti-position-object-stage><img src="/plain.svg" alt="A plain on Mars"/><qti-position-object-interaction response-identifier="RESPONSE" max-choices="1"${anchor}><img src="/rover.svg" alt="A rover" width="40" height="40"/></qti-position-object-interaction></qti-position-object-stage>`,
    '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="point"/>',
  );
}

/**
 * The interaction of `markup`, once its stage's image, of 400 by 300
 * units, has loaded at its natural size, with the overlay drawn over it
 * and its object, placed as `shown` asks.
 */
async function placeStage(markup: string, shown?: Placement) {
  await resizeViewport(1280, 900);
  const placed = await placeInteraction(
    markup,
    "provatia-position-object-interaction",
    shown,
  );
  await standInImages(placed.component, {
    "/plain.svg": { width: 400, height: 300 },
  });
  const part = (selector: string) => {
    const found =
      placed.component.shadowRoot?.querySelector<HTMLElement>(selector);
    if (!found) {
      throw new Error(`the interaction shows no ${selector}`);
    }
    return found;
  };
  toWholePixel(placed.component, part(".overlay"));
  /**
   * Drags the object, grabbed at `grab` of its image in CSS pixels, to
   * `target` of the overlay.
   */
  const dragObject = async (
    grab: { x: number; y: number },
    target: { x: number; y: number },
  ) => {
    const image = placed.component.querySelector("img[alt='A rover']");
    if (!image) {
      throw new Error("the interaction shows no object");
    }
    const tray = part(".object");
    const box = image.getBoundingClientRect();
    const padding = tray.getBoundingClientRect();
    // Playwright places the pointer from the corner of the padding box, and
    // WebKit tells of it in whole pixels.
    await userEvent.dragAndDrop(tray, part(".overlay"), {
      sourcePosition: {
        x: Math.round(box.left + grab.x) - padding.left - tray.clientLeft,
        y: Math.round(box.top + grab.y) - padding.top - tray.clientTop,
      },
      targetPosition: target,
    });
  };
  return { ...placed, part, dragObject };
}

/**
 * player/rendering#Position object
 */
test("dragging the object to 200 150 of a stage image shown at its natural size records the point 200 150, with the object centred there", async () => {
  const { component, dragObject, part, reported } = await placeStage(landing());
  expect(part(".overlay").getAttribute("viewBox")).toBe("0 0 400 300");
  expect(part(".overlay").getBoundingClientRect().width).toBe(400);
  await dragObject({ x: 20, y: 20 }, { x: 200, y: 150 });
  expect(reported.get("RESPONSE")).toEqual({ base: { point: [200, 150] } });
  await component.updateComplete;
  const placed = part(".placed");
  expect(
    ["x", "y", "width", "height"].map((name) => placed.getAttribute(name)),
  ).toEqual(["180", "130", "40", "40"]);
});

/** player/rendering#Image that a stylesheet sets apart */
test("an object dropped on an image with a margin of its own records the point of the image, and is shown there", async () => {
  const { item, component, dragObject, part, reported } =
    await placeStage(landing());
  const style = document.createElement("style");
  style.textContent = "img { margin: 8px; }";
  bodyRoot(item).prepend(style);
  // The overlay lies over the margin too.
  await expect
    .poll(() =>
      part(".overlay")
        .getAttribute("viewBox")
        ?.split(" ")
        .map((length) => Math.round(Number(length))),
    )
    .toEqual([-8, -8, 416, 316]);
  await dragObject({ x: 20, y: 20 }, { x: 108, y: 108 });
  expect(reported.get("RESPONSE")).toEqual({ base: { point: [100, 100] } });
  await component.updateComplete;
  const { x, y } = part(".placed").getBoundingClientRect();
  const image = component.querySelector("img")?.getBoundingClientRect();
  expect([x - (image?.x ?? 0), y - (image?.y ?? 0)]).toEqual([80, 80]);
});

/** player/rendering#Object whose picture is drawn in a part of its box */
test("an object that a stylesheet draws at one end of its box records the point under the centre that is seen", async () => {
  const { item, component, dragObject, reported } = await placeStage(landing());
  const style = document.createElement("style");
  style.textContent =
    "img[alt='A rover'] { width: 80px; height: 40px; object-fit: contain; object-position: left; }";
  bodyRoot(item).prepend(style);
  await expect
    .poll(() => component.querySelector("img[alt='A rover']")?.clientWidth)
    .toBe(80);
  await dragObject({ x: 20, y: 20 }, { x: 100, y: 100 });
  expect(reported.get("RESPONSE")).toEqual({ base: { point: [100, 100] } });
});

test("an object grabbed near its corner and dropped records the point of the stage under its centre, not under the pointer", async () => {
  const { dragObject, reported } = await placeStage(landing());
  await dragObject({ x: 5, y: 5 }, { x: 100, y: 100 });
  // The rover is 40 by 40 units, grabbed 5 units from its corner, so its
  // centre lies 15 units right of and below the pointer.
  expect(reported.get("RESPONSE")).toEqual({ base: { point: [115, 115] } });
});

test("an object dragged as its item leaves the page, as at a break, is on the stage no more once the item is back", async () => {
  const { item, component, part, reported } = await placeStage(landing());
  const page = item.parentElement;
  const from = part(".object").getBoundingClientRect();
  const to = part(".overlay").getBoundingClientRect();
  const move = (
    type: "mousePressed" | "mouseMoved" | "mouseReleased",
    box: DOMRect,
  ) =>
    chromiumProtocol().send("Input.dispatchMouseEvent", {
      type,
      x: box.x + 20,
      y: box.y + 20,
      button: "left",
      buttons: 1,
      clickCount: 1,
    });
  await move("mousePressed", from);
  await move("mouseMoved", to);
  await expect.poll(() => part(".placed")).toBeTruthy();
  item.remove();
  await move("mouseReleased", from);
  page?.append(item);
  await component.updateComplete;
  expect(component.shadowRoot?.querySelector(".placed")).toBeNull();
  expect(reported).toEqual(new Map());
});

test("without dragging, tapping the stage places the object there, in place of the one placed", async () => {
  const { part, reported } = await placeStage(landing());
  await userEvent.click(part(".surface"), { position: { x: 100, y: 50 } });
  await userEvent.click(part(".surface"), { position: { x: 300, y: 250 } });
  expect(reported.get("RESPONSE")).toEqual({ base: { point: [300, 250] } });
});

test("read-only, the object refuses a drag, and the stage a tap and the keyboard's placement", async () => {
  const responses = { RESPONSE: { base: { point: [100, 100] } } };
  const { component, part, reported } = await placeStage(landing(), {
    responses,
    readOnly: true,
  });
  for (const modality of MODALITIES) {
    if (modality === "keyboard") {
      await moveCursor(part(".surface"), 0, 0);
      continue;
    }
    if (modality !== "tapping") {
      await drag(part(".object"), part(".overlay"), modality);
    }
    const box = part(".overlay").getBoundingClientRect();
    await tapAt(
      part(".surface"),
      { x: box.left + 300, y: box.top + 250 },
      modality === "tapping" ? "touch" : modality,
    );
  }
  expect(component.response).toEqual(responses.RESPONSE);
  expect(reported).toEqual(new Map());
});

test("the object's center-point is the point of it drawn on the point recorded", async () => {
  const { component, part } = await placeStage(landing("10 30"));
  await userEvent.click(part(".surface"), { position: { x: 200, y: 150 } });
  await component.updateComplete;
  const placed = part(".placed");
  expect([placed.getAttribute("x"), placed.getAttribute("y")]).toEqual([
    "190",
    "120",
  ]);
});

test("an object dropped once the item became read-only is not shown where it was dropped", async () => {
  const { item, component, dragObject, part, reported } =
    await placeStage(landing());
  part(".object").addEventListener("gotpointercapture", () => {
    item.readOnly = true;
  });
  await dragObject({ x: 20, y: 20 }, { x: 200, y: 150 });
  await item.updateComplete;
  await component.updateComplete;
  expect(reported.has("RESPONSE")).toBe(false);
  expect(component.shadowRoot?.querySelector(".placed")).toBeNull();
});
