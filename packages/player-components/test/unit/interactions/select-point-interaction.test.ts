import {
  activate,
  MODALITIES,
  moveCursor,
  tapAt,
} from "@provatia/player-testing/modalities";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import {
  bodyRoot,
  partOf,
  placeInteraction,
  type Placement,
} from "../../placed-item.ts";
import { standInImages } from "../../stand-in-images.ts";
import { resizeViewport } from "../../viewport.ts";

/** A select point interaction of `cardinality` over the map, of `maxChoices`. */
function crater(cardinality: string, maxChoices: number): string {
  return itemMarkup(
    `<qti-select-point-interaction response-identifier="RESPONSE" max-choices="${String(maxChoices)}"><qti-prompt>Mark the crater.</qti-prompt><img src="/map.svg" alt="A map of Mars" width="400" height="300"/></qti-select-point-interaction>`,
    `<qti-response-declaration identifier="RESPONSE" cardinality="${cardinality}" base-type="point"/>`,
  );
}

/**
 * The interaction of `markup`, placed as `shown` asks, its image, and the
 * surface of its image.
 */
async function placeImage(markup: string, shown?: Placement) {
  const placed = await placeInteraction(
    markup,
    "provatia-select-point-interaction",
    shown,
  );
  await standInImages(placed.component);
  const image = placed.component.querySelector("img");
  const surface =
    placed.component.shadowRoot?.querySelector<SVGElement>(".surface");
  if (!image || !surface) {
    throw new Error("the interaction shows no image");
  }
  return { ...placed, image, surface };
}

/**
 * player/rendering#Select point
 */
test("a point marked on a 400 by 300 image shown at 800 by 600 CSS pixels is recorded in the image's coordinates", async () => {
  await resizeViewport(1280, 900);
  const { image, surface, reported } = await placeImage(crater("single", 1));
  image.style.width = "800px";
  expect(surface.getBoundingClientRect().width).toBe(800);
  await userEvent.click(surface, { position: { x: 120, y: 80 } });
  expect(reported.get("RESPONSE")).toEqual({ base: { point: [60, 40] } });
});

/** player/rendering#Image that a stylesheet sets apart */
test.each([
  ["en", "img { margin: 8px; }", 0],
  ["en", "img { border: 5px solid; padding: 10px; }", 15],
  ["en", "img { border: 5px solid; zoom: 2; }", 10],
  ["en", "img { width: 50%; }", 0],
  ["en", "div { line-height: 1.5; }", 0],
  ["ar", "", 0],
])(
  "in an item in %s with the stylesheet '%s' a point is recorded, and marked, where the image is pressed",
  async (language, stylesheet, frame) => {
    await resizeViewport(1280, 900);
    const { item, component, image, surface, reported } = await placeImage(
      crater("single", 1).replace(" title=", ` xml:lang="${language}" title=`),
    );
    const style = document.createElement("style");
    style.textContent = stylesheet;
    bodyRoot(item).prepend(style);
    const { left, top, width, height } = image.getBoundingClientRect();
    const placeOf = (x: number, y: number) => ({
      x: left + frame + (x / 400) * (width - 2 * frame),
      y: top + frame + (y / 300) * (height - 2 * frame),
    });
    // Once the surface lies over the image.
    const end = placeOf(400, 300);
    await expect
      .poll(() => {
        const { right, bottom } = surface.getBoundingClientRect();
        return Math.hypot(right - end.x, bottom - end.y);
      })
      .toBeLessThan(1);
    const pressed = placeOf(80, 290);
    await tapAt(surface, pressed, "pointer");
    expect(reported.get("RESPONSE")).toEqual({ base: { point: [80, 290] } });
    await component.updateComplete;
    const mark = partOf(component, ".mark", "mark").getBoundingClientRect();
    expect(
      Math.hypot(
        mark.x + mark.width / 2 - pressed.x,
        mark.y + mark.height / 2 - pressed.y,
      ),
    ).toBeLessThan(1);
  },
);

test("with the keyboard, the image shows a cursor at its centre that the arrow keys move, and Enter marks a point there, or removes it", async () => {
  const { component, surface, reported } = await placeImage(
    crater("multiple", 2),
  );
  surface.focus();
  await userEvent.keyboard("{Shift>}{ArrowLeft}{/Shift}{ArrowUp}{Enter}");
  expect(reported.get("RESPONSE")).toEqual({
    list: { point: [[190, 149]] },
  });
  await component.updateComplete;
  expect(
    component.shadowRoot?.querySelector(".points li span")?.textContent.trim(),
  ).toBe("Point 190, 149");
  await userEvent.keyboard("{Enter}");
  expect(reported.get("RESPONSE")).toEqual({ list: null });
});

test("the cursor shows while the keyboard operates the image, and not after a point the pointer marks", async () => {
  const { component, surface } = await placeImage(crater("multiple", 2));
  const cursor = () => component.shadowRoot?.querySelector(".cursor") ?? null;
  await userEvent.click(surface);
  await component.updateComplete;
  expect(cursor()).toBeNull();
  await userEvent.keyboard("{ArrowLeft}");
  await component.updateComplete;
  expect(cursor()).not.toBeNull();
});

/** player/rendering#Image reached by the keyboard */
test("what the keys do is shown once the keyboard reaches the image, until the pointer presses it", async () => {
  const { component, surface } = await placeImage(crater("multiple", 2));
  const isShown = async () => {
    await component.updateComplete;
    return partOf(component, "#keys", "keys told").checkVisibility();
  };
  expect(await isShown()).toBe(false);
  await userEvent.tab();
  expect(component.shadowRoot?.activeElement).toBe(surface);
  expect(await isShown()).toBe(true);
  await userEvent.tab();
  expect(component.shadowRoot?.activeElement).toBeNull();
  expect(await isShown()).toBe(true);
  await userEvent.click(surface);
  expect(await isShown()).toBe(false);
});

test("the image is named by its alternative text, and described by its prompt and by how the keyboard places and removes points", async () => {
  const { component, surface } = await placeImage(crater("single", 1));
  expect(surface.getAttribute("role")).toBe("application");
  expect(surface.getAttribute("aria-label")).toBe("A map of Mars");
  expect(surface.getAttribute("aria-describedby")).toBe("prompt keys");
  const keys = component.shadowRoot?.querySelector("#keys");
  expect(keys?.textContent.trim()).toBe(ENGLISH.strings.point.keys);
  expect(keys?.getAttribute("lang")).toBe("en");
});

test("read-only, the image refuses a point marked or removed with the pointer, touch, and the keyboard, and the control of a point refuses its activation", async () => {
  const responses = { RESPONSE: { list: { point: [[200, 150]] } } };
  const { component, surface, reported } = await placeImage(
    crater("multiple", 0),
    { responses, readOnly: true },
  );
  const remove = partOf(component, ".points button", "control of a point");
  for (const modality of MODALITIES) {
    if (modality === "keyboard") {
      await moveCursor(surface, 0, 0);
    } else {
      const box = surface.getBoundingClientRect();
      await tapAt(
        surface,
        { x: box.left + box.width / 4, y: box.top + box.height / 4 },
        modality,
      );
    }
    await activate(remove, modality);
  }
  expect(remove.getAttribute("aria-disabled")).toBe("true");
  expect(component.shadowRoot?.activeElement).toBe(remove);
  expect(component.response).toEqual(responses.RESPONSE);
  expect(reported).toEqual(new Map());
});

/** player/rendering#Point marked by a double click */
test("a double click marks its point once", async () => {
  const { surface, reported } = await placeImage(crater("multiple", 3));
  await userEvent.dblClick(surface, { position: { x: 60, y: 40 } });
  expect(reported.get("RESPONSE")).toEqual({ list: { point: [[60, 40]] } });
});

/** player/rendering#One choice replaced */
test("one point of a response that may hold several is replaced by the next", async () => {
  const { surface, reported } = await placeImage(crater("multiple", 1));
  surface.focus();
  await userEvent.keyboard("{Enter}{Shift>}{ArrowRight}{/Shift}{Enter}");
  expect(reported.get("RESPONSE")).toEqual({
    list: { point: [[210, 150]] },
  });
});

test("once max-choices points are marked, a further point is refused with the message of the maximum", async () => {
  const { component, surface, reported } = await placeImage(
    crater("multiple", 2),
  );
  surface.focus();
  await userEvent.keyboard(
    "{Enter}{Shift>}{ArrowRight}{/Shift}{Enter}{Shift>}{ArrowRight}{/Shift}{Enter}",
  );
  expect(reported.get("RESPONSE")).toEqual({
    list: {
      point: [
        [200, 150],
        [210, 150],
      ],
    },
  });
  await component.updateComplete;
  expect(component.querySelector('[slot="messages"]')?.textContent).toBe(
    ENGLISH.strings.constraints.max_choices,
  );
});

test("bound to a container without max-choices, the candidate marks points without limit", async () => {
  const { reported, surface } = await placeImage(
    itemMarkup(
      '<qti-select-point-interaction response-identifier="RESPONSE"><img src="/map.svg" alt="A map of Mars" width="400" height="300"/></qti-select-point-interaction>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="point"/>',
    ),
  );
  surface.focus();
  await userEvent.keyboard(
    "{Enter}{Shift>}{ArrowRight}{/Shift}{Enter}{Shift>}{ArrowRight}{/Shift}{Enter}",
  );
  expect(reported.get("RESPONSE")).toEqual({
    list: {
      point: [
        [200, 150],
        [210, 150],
        [220, 150],
      ],
    },
  });
});

test("a point the keyboard places at the edge of an image whose height is no whole number of units is in whole units, as a point is", async () => {
  const { component, reported } = await placeInteraction(
    crater("single", 1).replace(' height="300"', ""),
    "provatia-select-point-interaction",
  );
  // 400 wide, and so 266.67 high.
  await standInImages(component, { "/map.svg": { width: 300, height: 200 } });
  partOf(component, ".surface", "surface").focus();
  await userEvent.keyboard(
    `{Shift>}${"{ArrowDown}".repeat(14)}${"{ArrowLeft}".repeat(21)}{/Shift}{Enter}`,
  );
  expect(reported.get("RESPONSE")).toEqual({ base: { point: [0, 266] } });
});

test("an arrow key pressed as a shortcut of the browser moves no cursor and is left to the browser", async () => {
  const { component, surface } = await placeImage(crater("single", 1));
  surface.focus();
  const key = (init: KeyboardEventInit) =>
    surface.dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "ArrowLeft",
        cancelable: true,
        ...init,
      }),
    );
  expect(key({ altKey: true })).toBe(true);
  expect(key({})).toBe(false);
  await component.updateComplete;
  expect(
    component.shadowRoot?.querySelector(".cursor circle")?.getAttribute("cx"),
  ).toBe("199");
});
