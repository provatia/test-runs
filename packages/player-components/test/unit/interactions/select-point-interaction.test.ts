import { nextEvent } from "@provatia/browser-testing/events";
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
import { accessibleNodes } from "../../accessibility-tree.ts";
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

/** The interaction that {@link placeImage} places. */
type PlacedImage = Awaited<ReturnType<typeof placeImage>>;

/** Where a picture is drawn, from the corner of its box: x, y, width, height. */
type Place = readonly [number, number, number, number];

/** Where the surface lies, from the corner of the box of the image. */
function placeOf({ image, surface }: PlacedImage): number[] {
  const { left, top } = image.getBoundingClientRect();
  const { x, y, width, height } = surface.getBoundingClientRect();
  return [x - left, y - top, width, height].map(Math.round);
}

/**
 * Presses the picture, drawn at a place of its box, where its point 80, 120 is,
 * and expects that point to be recorded, and marked there.
 */
async function expectPressed(
  { component, image, surface, reported }: PlacedImage,
  [x, y, width, height]: Place,
): Promise<void> {
  const { left, top } = image.getBoundingClientRect();
  const pressed = {
    x: left + x + (width * 80) / 400,
    y: top + y + (height * 120) / 300,
  };
  await tapAt(surface, pressed, "pointer");
  expect(reported.get("RESPONSE")).toEqual({ base: { point: [80, 120] } });
  await component.updateComplete;
  const mark = partOf(component, ".mark", "mark").getBoundingClientRect();
  expect(
    Math.hypot(
      mark.x + mark.width / 2 - pressed.x,
      mark.y + mark.height / 2 - pressed.y,
    ),
  ).toBeLessThan(1);
}

/** player/rendering#Picture drawn in a part of its box */
test.each<[string, Place]>([
  ["object-fit: contain", [100, 0, 400, 300]],
  ["object-fit: contain; object-position: left top", [0, 0, 400, 300]],
  [
    "object-fit: contain; object-position: right 10px top 0",
    [190, 0, 400, 300],
  ],
  [
    "height: 360px; object-fit: scale-down; object-position: 25%",
    [50, 30, 400, 300],
  ],
  ["object-fit: none; object-position: 0 -20px", [0, -20, 400, 300]],
  ["object-fit: cover", [0, -75, 600, 450]],
  [
    "object-fit: contain; padding: 0 20px; border: 5px solid",
    [107, 5, 387, 290],
  ],
  [
    "object-fit: contain; width: 300px; height: 150px; zoom: 2",
    [100, 0, 400, 300],
  ],
  ["object-fit: fill", [0, 0, 600, 300]],
])(
  "with '%s' in a box of another shape, a point is that of the picture where it is drawn, and marked there",
  async (declarations, place) => {
    await resizeViewport(1280, 900);
    const placed = await placeImage(crater("single", 1));
    const { item, component, image, surface } = placed;
    const style = document.createElement("style");
    style.textContent = `img[alt] { box-sizing: border-box; width: 600px; height: 300px; ${declarations}; }`;
    bodyRoot(item).prepend(style);
    await expect.poll(() => placeOf(placed)).toEqual(place);
    await expectPressed(placed, place);
    // What the box cuts off of the picture is over nothing beside it.
    const { left, top } = image.getBoundingClientRect();
    expect(
      component.shadowRoot?.elementFromPoint(left + 300, top - 2),
    ).not.toBe(surface);
  },
);

/** player/rendering#Drawing of another shape than its declared size */
test("a drawing is shown in the middle of the box its declared size gives, and a point counts from that box", async () => {
  await resizeViewport(1280, 900);
  const { image, surface, reported } = await placeImage(crater("single", 1));
  const loaded = nextEvent(image, "load");
  image.src = `data:image/svg+xml,${encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100"><rect width="200" height="100" fill="#b5502c"/></svg>',
  )}`;
  await loaded;
  const { width, height } = image.getBoundingClientRect();
  expect([width, height]).toEqual([400, 300]);
  await userEvent.click(surface, { position: { x: 300, y: 210 } });
  expect(reported.get("RESPONSE")).toEqual({ base: { point: [300, 210] } });
});

/** player/rendering#Stylesheet that loads after the picture */
test("a picture that a stylesheet fits into its box after it is shown is pressed, and marked, where it is drawn", async () => {
  await resizeViewport(1280, 900);
  const placed = await placeImage(crater("single", 1));
  const { item, component, image } = placed;
  image.style.cssText = "width: 600px; height: 300px";
  await expect.poll(() => placeOf(placed)).toEqual([0, 0, 600, 300]);
  const link = document.createElement("link");
  link.rel = "stylesheet";
  link.href = "data:text/css,img { object-fit: contain }";
  const loaded = nextEvent(link, "load");
  bodyRoot(item).prepend(link);
  await loaded;
  await component.updateComplete;
  expect(placeOf(placed)).toEqual([100, 0, 400, 300]);
  await expectPressed(placed, [100, 0, 400, 300]);
});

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

/** player/accessibility#Cursor over a picture */
test("a screen reader hears where the arrow keys move the cursor, against the size of the image, and that a point is placed or removed there", async () => {
  const { component, surface } = await placeImage(crater("multiple", 2));
  const status = partOf(component, '[role="status"]', "status");
  surface.focus();
  const heard: (string | null)[] = [];
  for (const key of ["{ArrowUp}", "{Enter}", "{Enter}"]) {
    await userEvent.keyboard(key);
    await component.updateComplete;
    heard.push(status.textContent);
  }
  expect(heard).toEqual([
    "200 of 400 across, 149 of 300 down.",
    "Point placed.",
    "Point removed.",
  ]);
});

test("the control that removes a point is named with the point, its words apart", async () => {
  const { surface } = await placeImage(crater("multiple", 2));
  surface.focus();
  await userEvent.keyboard("{Enter}");
  await expect
    .poll(async () =>
      (await accessibleNodes())
        .filter(({ role }) => role === "button")
        .map(({ name }) => name),
    )
    .toContain("Remove Point 200, 150");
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
