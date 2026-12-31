import { activate, MODALITIES } from "@provatia/player-testing/modalities";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import {
  RenderingFailedEvent,
  UnloadableImageError,
} from "../../../src/index.ts";
import { hostReadOnly } from "../../accessibility-tree.ts";
import { bodyRoot, placeInteraction } from "../../placed-item.ts";
import { placeHotspots, standInImages } from "../../stand-in-images.ts";
import { resizeViewport } from "../../viewport.ts";

/** A hotspot interaction of three planets of an image, bound to `cardinality`. */
function planets(cardinality: string, maxChoices: number): string {
  return itemMarkup(
    `<qti-hotspot-interaction response-identifier="RESPONSE" max-choices="${String(maxChoices)}"><qti-prompt>Select Mars.</qti-prompt><img src="/orbits.svg" alt="Three planets" width="400" height="200"/><qti-hotspot-choice identifier="H1" shape="circle" coords="140,100,30" hotspot-label="Mercury"/><qti-hotspot-choice identifier="H2" shape="rect" coords="210,70,270,130" hotspot-label="Earth"/><qti-hotspot-choice identifier="H3" shape="poly" coords="320,80,360,80,360,120,320,120" hotspot-label="Mars"/></qti-hotspot-interaction>`,
    `<qti-response-declaration identifier="RESPONSE" cardinality="${cardinality}" base-type="identifier"/>`,
  );
}

/**
 * player/rendering#Hotspot
 */
test("each hotspot is drawn in its shape, named by its label, and selecting one records it", async () => {
  const { component, hotspot, reported } = await placeHotspots(
    planets("single", 1),
    "provatia-hotspot-interaction",
  );
  expect(
    ["H1", "H2", "H3"].map((identifier) => [
      hotspot(identifier).querySelector(".line > *")?.localName,
      hotspot(identifier).getAttribute("aria-label"),
    ]),
  ).toEqual([
    ["circle", "Mercury"],
    ["rect", "Earth"],
    ["polygon", "Mars"],
  ]);
  await userEvent.click(hotspot("H3"));
  expect(reported.get("RESPONSE")).toEqual({ base: { identifier: "H3" } });
  await component.updateComplete;
  expect(hotspot("H3").getAttribute("aria-checked")).toBe("true");
  hotspot("H3").focus();
  await userEvent.keyboard("{ArrowRight}");
  expect(reported.get("RESPONSE")).toEqual({ base: { identifier: "H1" } });
});

/** player/accessibility#Ring of a hotspot at the edge of a picture */
test("a hotspot at the edge of a picture that its box cuts off shows its ring past that edge, and no more", async () => {
  await resizeViewport(1280, 900);
  const { item, component, hotspot } = await placeHotspots(
    itemMarkup(
      '<qti-hotspot-interaction response-identifier="RESPONSE" max-choices="1"><img src="/orbits.svg" alt="Three planets" width="400" height="300"/><qti-hotspot-choice identifier="ALL" shape="rect" coords="0,0,400,300" hotspot-label="All of them"/></qti-hotspot-interaction>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>',
    ),
    "provatia-hotspot-interaction",
  );
  component.style.margin = "40px";
  const style = document.createElement("style");
  style.textContent =
    "img[alt] { width: 600px; height: 300px; object-fit: cover; }";
  bodyRoot(item).prepend(style);
  // After a key, a script gives the focus as the keyboard does.
  await userEvent.keyboard("{Tab}");
  hotspot("ALL").focus();
  /** The part of the hotspot drawn at `x` and `y` from the box's corner. */
  const drawnAt = (x: number, y: number) => {
    const { left = 0, top = 0 } =
      component.querySelector("img")?.getBoundingClientRect() ?? {};
    return component.shadowRoot
      ?.elementFromPoint(left + x, top + y)
      ?.closest(".hotspot > g")
      ?.getAttribute("class");
  };
  await expect.poll(() => drawnAt(605, 150)).toBe("focus-line");
  expect(drawnAt(300, -14)).toBeUndefined();
});

test("read-only, checkbox hotspots refuse the pointer, touch, and the keyboard, keep the response, and are marked aria-readonly and aria-disabled", async () => {
  const responses = { RESPONSE: { list: { identifier: ["H1"] } } };
  const { component, hotspot, reported } = await placeHotspots(
    planets("multiple", 0),
    "provatia-hotspot-interaction",
    { responses, readOnly: true },
  );
  for (const modality of MODALITIES) {
    for (const identifier of ["H2", "H1"]) {
      await activate(hotspot(identifier), modality);
    }
  }
  expect(component.response).toEqual(responses.RESPONSE);
  expect(reported).toEqual(new Map());
  expect(
    ["H1", "H2", "H3"].map((identifier) => [
      hotspot(identifier).getAttribute("aria-checked"),
      hotspot(identifier).getAttribute("aria-readonly"),
      hotspot(identifier).getAttribute("aria-disabled"),
    ]),
  ).toEqual([
    ["true", "true", "true"],
    ["false", "true", "true"],
    ["false", "true", "true"],
  ]);
});

test("read-only, radio hotspots refuse the pointer, touch, and the keyboard, whose arrow keys move only the focus, are marked aria-disabled, and their group is read-only", async () => {
  const responses = { RESPONSE: { base: { identifier: "H1" } } };
  const { component, hotspot, reported } = await placeHotspots(
    planets("single", 1),
    "provatia-hotspot-interaction",
    { responses, readOnly: true },
  );
  for (const modality of MODALITIES) {
    await activate(hotspot("H3"), modality);
  }
  expect(component.shadowRoot?.activeElement).toBe(hotspot("H3"));
  expect(component.response).toEqual(responses.RESPONSE);
  expect(reported).toEqual(new Map());
  expect(hotspot("H1").getAttribute("aria-checked")).toBe("true");
  expect(hostReadOnly(component)).toBe("true");
  expect(hotspot("H1").getAttribute("aria-disabled")).toBe("true");
});

test("with several to select, once max-choices are selected the other hotspots refuse activation", async () => {
  const { component, hotspot, reported } = await placeHotspots(
    planets("multiple", 2),
    "provatia-hotspot-interaction",
  );
  await userEvent.click(hotspot("H1"));
  await userEvent.click(hotspot("H3"));
  await component.updateComplete;
  expect(hotspot("H2").getAttribute("role")).toBe("checkbox");
  expect(hotspot("H2").getAttribute("aria-disabled")).toBe("true");
  hotspot("H2").dispatchEvent(new MouseEvent("click", { bubbles: true }));
  expect(reported.get("RESPONSE")).toEqual({
    list: { identifier: ["H1", "H3"] },
  });
});

/** player/rendering#One choice replaced */
test("one hotspot of a response that may hold several is a radio button, which the next one replaces", async () => {
  const { hotspot, reported } = await placeHotspots(
    planets("multiple", 1),
    "provatia-hotspot-interaction",
  );
  await userEvent.click(hotspot("H1"));
  expect(hotspot("H1").getAttribute("role")).toBe("radio");
  await userEvent.click(hotspot("H2"));
  expect(reported.get("RESPONSE")).toEqual({ list: { identifier: ["H2"] } });
});

test("in an interaction of the class qti-unselected-hidden, a hotspot is drawn only once selected", async () => {
  const { hotspot } = await placeHotspots(
    planets("multiple", 0).replace(
      "<qti-hotspot-interaction ",
      '<qti-hotspot-interaction class="qti-unselected-hidden" ',
    ),
    "provatia-hotspot-interaction",
  );
  const stroke = (identifier: string) => {
    const line = hotspot(identifier).querySelector(".line");
    if (line === null) {
      throw new Error(`the interaction draws no line of ${identifier}`);
    }
    return getComputedStyle(line).stroke;
  };
  expect(stroke("H3")).toBe("rgba(0, 0, 0, 0)");
  await userEvent.click(hotspot("H3"));
  expect(stroke("H3")).not.toBe("rgba(0, 0, 0, 0)");
  expect(stroke("H1")).toBe("rgba(0, 0, 0, 0)");
});

test("a hotspot focused from the keyboard is ringed in its shape by the focus colour between bands of the surface's colour, in place of the browser's outline", async () => {
  const { component, hotspot } = await placeHotspots(
    planets("single", 1),
    "provatia-hotspot-interaction",
  );
  const ring = (part: string) => {
    const found = hotspot("H1").querySelector(part);
    if (!found) {
      throw new Error(`the hotspot draws no ${part}`);
    }
    return getComputedStyle(found);
  };
  expect(ring(".focus-line").display).toBe("none");
  await userEvent.tab();
  expect(component.shadowRoot?.activeElement).toBe(hotspot("H1"));
  expect(getComputedStyle(hotspot("H1")).outlineStyle).toBe("none");
  expect(ring(".focus-line").display).not.toBe("none");
  expect(ring(".focus-halo").display).not.toBe("none");
  expect(ring(".focus-line").stroke).not.toBe(ring(".focus-halo").stroke);
  expect(Number.parseFloat(ring(".focus-halo").strokeWidth)).toBeGreaterThan(
    Number.parseFloat(ring(".focus-line").strokeWidth),
  );
  expect(Number.parseFloat(ring(".focus-line").strokeWidth)).toBeGreaterThan(
    Number.parseFloat(ring(".halo").strokeWidth),
  );
});

test("an image the item renderer shows by its fallback content, as an SVG object, draws no hotspots and is reported as an unloadable image", async () => {
  const reported: Error[] = [];
  const report = (event: RenderingFailedEvent) => {
    reported.push(event.error);
  };
  document.body.addEventListener(RenderingFailedEvent.type, report);
  try {
    const { component } = await placeInteraction(
      itemMarkup(
        '<qti-hotspot-interaction response-identifier="RESPONSE"><object data="/orbits.svg" type="image/svg+xml" width="400" height="200">Three planets</object><qti-hotspot-choice identifier="H1" shape="default" hotspot-label="All"/></qti-hotspot-interaction>',
        '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>',
      ),
      "provatia-hotspot-interaction",
    );
    expect(component.shadowRoot?.querySelector(".hotspot")).toBeNull();
    expect(reported).toHaveLength(1);
    expect(reported[0]).toBeInstanceOf(UnloadableImageError);
  } finally {
    document.body.removeEventListener(RenderingFailedEvent.type, report);
  }
});

test("an image that declares its width alone takes its height in the proportions of its file", async () => {
  const placed = await placeInteraction(
    itemMarkup(
      '<qti-hotspot-interaction response-identifier="RESPONSE"><img src="/wide.svg" alt="A wide map" width="400"/><qti-hotspot-choice identifier="H1" shape="default" hotspot-label="All"/></qti-hotspot-interaction>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>',
    ),
    "provatia-hotspot-interaction",
  );
  await standInImages(placed.component, {
    "/wide.svg": { width: 800, height: 400 },
  });
  expect(
    placed.component.shadowRoot
      ?.querySelector(".overlay")
      ?.getAttribute("viewBox"),
  ).toBe("0 0 400 200");
});

test("an image that does not load leaves no hotspot to answer on, until it does", async () => {
  const { component } = await placeInteraction(
    planets("single", 1),
    "provatia-hotspot-interaction",
  );
  const hotspots = () =>
    component.shadowRoot?.querySelectorAll("[data-choice-identifier]").length;
  await expect.poll(hotspots).toBe(0);
  await standInImages(component);
  expect(hotspots()).toBe(3);
});
