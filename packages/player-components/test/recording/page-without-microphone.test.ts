/**
 * The recording interaction, and its module for other players, on a page
 * whose permissions policy allows the microphone to no origin, as the
 * project's server serves it.
 */
import { expect, test } from "vitest";

import { itemMarkup } from "../../samples/items.ts";
import { bodyRoot, placeItem } from "../placed-item.ts";
import { placeModule, said, startOf } from "../placed-module.ts";

/** player/rendering#Host page that does not allow the microphone */
test("on a page that allows the microphone to no origin, the recording interaction says this page cannot record, and asks for nothing", async () => {
  const item = placeItem(
    itemMarkup(
      '<qti-portable-custom-interaction response-identifier="RESPONSE" module="recording" custom-interaction-type-identifier="urn:provatia:interaction:recording" data-preparation-seconds="20" data-response-seconds="40"><qti-interaction-modules><qti-interaction-module id="recording" primary-path="modules/recording"/></qti-interaction-modules><qti-interaction-markup/></qti-portable-custom-interaction>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>',
    ),
  );
  await item.updateComplete;
  const component = bodyRoot(item).querySelector(
    "provatia-recording-interaction",
  );
  const status = () =>
    component?.shadowRoot?.querySelector('[role="status"]')?.textContent.trim();
  await expect
    .poll(status)
    .toBe(
      "This page cannot record your answer. Go on, and tell whoever gave you the test.",
    );
  expect(component?.shadowRoot?.querySelector('[role="timer"]')).toBeNull();
  expect(component?.shadowRoot?.querySelector("button")).toBeNull();
});

/** platform/questions#Another player that cannot record */
test("on a page that allows the microphone to no origin, the module says that the player cannot record, and offers no start", () => {
  const { dom } = placeModule();
  expect(said(dom)).toBe("This player cannot record a spoken answer.");
  expect(startOf(dom)).toBeUndefined();
});
