import { activate, MODALITIES } from "@provatia/player-testing/modalities";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { partOf } from "../../placed-item.ts";
import { placeHotspots } from "../../stand-in-images.ts";

/** A graphic associate interaction of three planets, of `maxAssociations`. */
function planets(maxAssociations: number): string {
  return itemMarkup(
    `<qti-graphic-associate-interaction response-identifier="RESPONSE" max-associations="${String(maxAssociations)}"><qti-prompt>Connect the planets with few moons.</qti-prompt><img src="/orbits.svg" alt="Three planets" width="400" height="200"/><qti-associable-hotspot identifier="H1" shape="circle" coords="140,100,30" hotspot-label="Mercury" match-max="1"/><qti-associable-hotspot identifier="H2" shape="circle" coords="240,100,30" hotspot-label="Earth" match-max="2"/><qti-associable-hotspot identifier="H3" shape="circle" coords="340,100,30" hotspot-label="Mars" match-max="1"/></qti-graphic-associate-interaction>`,
    '<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="pair"/>',
  );
}

/**
 * player/rendering#Graphic associate
 */
test("pressing H1 and then H3 records the pair H1 H3, drawn as a line between them and listed with a control that undoes it", async () => {
  const { component, hotspot, reported } = await placeHotspots(
    planets(2),
    "provatia-graphic-associate-interaction",
  );
  await userEvent.click(hotspot("H1"));
  await component.updateComplete;
  expect(hotspot("H1").getAttribute("aria-pressed")).toBe("true");
  await userEvent.click(hotspot("H3"));
  expect(reported.get("RESPONSE")).toEqual({
    list: { pair: [["H1", "H3"]] },
  });
  await component.updateComplete;
  const line = component.shadowRoot?.querySelector(".association .line line");
  expect(
    ["x1", "y1", "x2", "y2"].map((name) => line?.getAttribute(name)),
  ).toEqual(["140", "100", "340", "100"]);
  expect(hotspot("H1").getAttribute("aria-disabled")).toBe("true");
  expect(hotspot("H2").getAttribute("aria-disabled")).toBeNull();
  const remove =
    component.shadowRoot?.querySelector<HTMLElement>(".pairs button");
  if (!remove) {
    throw new Error("the pair is listed without a control that undoes it");
  }
  await userEvent.click(remove);
  expect(reported.get("RESPONSE")).toEqual({ list: null });
});

test("read-only, the hotspots and the control of a pair refuse the pointer, touch, and the keyboard, and keep the focus", async () => {
  const responses = { RESPONSE: { list: { pair: [["H1", "H2"]] } } };
  const { component, hotspot, reported } = await placeHotspots(
    planets(0),
    "provatia-graphic-associate-interaction",
    {
      responses,
      readOnly: true,
    },
  );
  const remove = partOf(component, ".pairs button", "control of a pair");
  for (const modality of MODALITIES) {
    for (const control of [hotspot("H2"), hotspot("H3"), remove]) {
      await activate(control, modality);
    }
  }
  expect(component.shadowRoot?.activeElement).toBe(remove);
  expect(hotspot("H2").getAttribute("aria-pressed")).toBe("false");
  for (const control of [hotspot("H2"), hotspot("H3"), remove]) {
    expect(control.getAttribute("aria-disabled")).toBe("true");
  }
  expect(component.response).toEqual(responses.RESPONSE);
  expect(reported).toEqual(new Map());
});

test("a hotspot that takes part in match-max pairs refuses activation by the label of its partner", async () => {
  const { component, hotspot, reported } = await placeHotspots(
    planets(0),
    "provatia-graphic-associate-interaction",
  );
  await userEvent.click(hotspot("H2"));
  await userEvent.click(hotspot("H3"));
  await component.updateComplete;
  expect(hotspot("H3").getAttribute("aria-disabled")).toBe("true");
  hotspot("H3").dispatchEvent(new MouseEvent("click", { bubbles: true }));
  await component.updateComplete;
  expect(hotspot("H3").getAttribute("aria-pressed")).toBe("false");
  expect(reported.get("RESPONSE")).toEqual({
    list: { pair: [["H2", "H3"]] },
  });
  expect(component.querySelector('[slot="messages"]')?.textContent).toBe(
    "The choice “Mars” is already matched with “Earth”.",
  );
});

/** player/rendering#One pair replaced */
test("where the interaction takes one pair in all, the next replaces it", async () => {
  const { hotspot, reported } = await placeHotspots(
    planets(1),
    "provatia-graphic-associate-interaction",
  );
  for (const identifier of ["H1", "H2", "H3", "H1"]) {
    await userEvent.click(hotspot(identifier));
  }
  expect(reported.get("RESPONSE")).toEqual({ list: { pair: [["H3", "H1"]] } });
});
