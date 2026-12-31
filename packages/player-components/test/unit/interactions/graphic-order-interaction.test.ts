import { activate, MODALITIES } from "@provatia/player-testing/modalities";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { placeHotspots } from "../../stand-in-images.ts";

/** A graphic order interaction of three planets, with `bounds` if any. */
function planets(bounds = ""): string {
  return itemMarkup(
    `<qti-graphic-order-interaction response-identifier="RESPONSE" ${bounds}><qti-prompt>Order the planets from the largest.</qti-prompt><img src="/orbits.svg" alt="Three planets" width="400" height="200"/><qti-hotspot-choice identifier="H1" shape="circle" coords="140,100,30" hotspot-label="Mercury"/><qti-hotspot-choice identifier="H2" shape="circle" coords="240,100,30" hotspot-label="Earth"/><qti-hotspot-choice identifier="H3" shape="circle" coords="340,100,30" hotspot-label="Mars"/></qti-graphic-order-interaction>`,
    '<qti-response-declaration identifier="RESPONSE" cardinality="ordered" base-type="identifier"/>',
  );
}

/**
 * player/rendering#Graphic order
 */
test("pressing the hotspots H2, H1, and H3 in turn records the ordered list H2, H1, H3, each drawn with its place, which begins its name", async () => {
  const { component, hotspot, reported } = await placeHotspots(
    planets(),
    "provatia-graphic-order-interaction",
  );
  for (const identifier of ["H2", "H1", "H3"]) {
    await userEvent.click(hotspot(identifier));
  }
  expect(reported.get("RESPONSE")).toEqual({
    list: { identifier: ["H2", "H1", "H3"] },
  });
  await component.updateComplete;
  expect(
    ["H1", "H2", "H3"].map((identifier) => [
      hotspot(identifier).getAttribute("aria-pressed"),
      hotspot(identifier).querySelector(".place text")?.textContent,
      hotspot(identifier).getAttribute("aria-label"),
    ]),
  ).toEqual([
    ["true", "2", "2 Mercury"],
    ["true", "1", "1 Earth"],
    ["true", "3", "3 Mars"],
  ]);
  expect(
    [...(component.shadowRoot?.querySelectorAll(".order li") ?? [])].map(
      (item) => item.textContent,
    ),
  ).toEqual(["Earth", "Mercury", "Mars"]);
});

test("a hotspot that content names with aria-label is named by its place followed by that label", async () => {
  const { component, hotspot } = await placeHotspots(
    planets().replace(
      'hotspot-label="Earth"',
      'hotspot-label="Earth" aria-label="The Earth"',
    ),
    "provatia-graphic-order-interaction",
  );
  await userEvent.click(hotspot("H1"));
  await userEvent.click(hotspot("H2"));
  await component.updateComplete;
  expect(hotspot("H2").getAttribute("aria-label")).toBe("2 The Earth");
  expect(hotspot("H3").getAttribute("aria-label")).toBe("Mars");
});

test("pressing an ordered hotspot takes it out of the order, and those after it move up", async () => {
  const { hotspot, reported } = await placeHotspots(
    planets(),
    "provatia-graphic-order-interaction",
  );
  for (const identifier of ["H2", "H1", "H3", "H2"]) {
    await userEvent.click(hotspot(identifier));
  }
  expect(reported.get("RESPONSE")).toEqual({
    list: { identifier: ["H1", "H3"] },
  });
});

test("read-only, the hotspots refuse the pointer, touch, and the keyboard, and keep the order", async () => {
  const responses = { RESPONSE: { list: { identifier: ["H2", "H1"] } } };
  const { component, hotspot, reported } = await placeHotspots(
    planets(),
    "provatia-graphic-order-interaction",
    {
      responses,
      readOnly: true,
    },
  );
  for (const modality of MODALITIES) {
    for (const identifier of ["H3", "H1"]) {
      await activate(hotspot(identifier), modality);
    }
  }
  expect(component.shadowRoot?.activeElement).toBe(hotspot("H1"));
  for (const identifier of ["H1", "H2", "H3"]) {
    expect(hotspot(identifier).getAttribute("aria-disabled")).toBe("true");
  }
  expect(component.response).toEqual(responses.RESPONSE);
  expect(reported).toEqual(new Map());
});

/** player/rendering#Maximum of an order without a minimum */
test("a maximum without a minimum bounds no order", async () => {
  const { hotspot, reported } = await placeHotspots(
    planets('max-choices="2"'),
    "provatia-graphic-order-interaction",
  );
  for (const identifier of ["H2", "H1", "H3"]) {
    await userEvent.click(hotspot(identifier));
  }
  expect(reported.get("RESPONSE")).toEqual({
    list: { identifier: ["H2", "H1", "H3"] },
  });
});

test("once max-choices hotspots are ordered, the others refuse activation with the message of the maximum", async () => {
  const { component, hotspot, reported } = await placeHotspots(
    planets('min-choices="1" max-choices="1"'),
    "provatia-graphic-order-interaction",
  );
  await userEvent.click(hotspot("H3"));
  await component.updateComplete;
  expect(hotspot("H1").getAttribute("aria-disabled")).toBe("true");
  hotspot("H1").dispatchEvent(new MouseEvent("click", { bubbles: true }));
  expect(reported.get("RESPONSE")).toEqual({
    list: { identifier: ["H3"] },
  });
  await component.updateComplete;
  expect(component.querySelector('[slot="messages"]')?.textContent).toBe(
    ENGLISH.strings.constraints.max_choices,
  );
});
