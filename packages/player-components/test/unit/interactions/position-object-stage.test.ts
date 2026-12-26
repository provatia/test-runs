/**
 * Several position object interactions on one stage, in the first item of a
 * page. A file of tests has a page of its own, so the module of the
 * interaction is still to load here, and then defines the elements of the
 * stage one after the other.
 */

import type { ResponseId } from "@provatia/kernel-client";
import { expect, test } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import { bodyRoot, placeInteraction } from "../../placed-item.ts";
import { standInImages } from "../../stand-in-images.ts";

const TAG = "provatia-position-object-interaction";
const ROVER = "ROVER" as ResponseId;
const LANDER = "LANDER" as ResponseId;

/** What each interaction of `item` shows on the stage: the objects placed. */
function objectsShown(item: HTMLElement): string[][] {
  return [...bodyRoot(item).querySelectorAll(TAG)].map((component) =>
    [...(component.shadowRoot?.querySelectorAll(".placed") ?? [])].map(
      (object) =>
        `${object.getAttribute("aria-label") ?? ""} at ${object.getAttribute("x") ?? ""}`,
    ),
  );
}

/** player/rendering#Objects of several interactions on one stage */
test("each interaction of a stage shows the objects of all, as they stand", async () => {
  const { item } = await placeInteraction(
    itemMarkup(
      '<qti-position-object-stage><img src="/plain.svg" alt="A plain on Mars" width="400" height="300"/><qti-position-object-interaction response-identifier="ROVER"><img src="/rover.svg" alt="A rover" width="40" height="40"/></qti-position-object-interaction><qti-position-object-interaction response-identifier="LANDER"><img src="/lander.svg" alt="A lander"/></qti-position-object-interaction></qti-position-object-stage>',
      [ROVER, LANDER]
        .map(
          (identifier) =>
            `<qti-response-declaration identifier="${identifier}" cardinality="single" base-type="point"/>`,
        )
        .join(""),
    ),
    TAG,
    {
      responses: {
        [ROVER]: { base: { point: [100, 100] } },
        [LANDER]: { base: { point: [300, 200] } },
      },
    },
  );
  for (const component of bodyRoot(item).querySelectorAll(TAG)) {
    await standInImages(component, {
      "/lander.svg": { width: 60, height: 60 },
    });
  }
  await item.updateComplete;
  expect(objectsShown(item)).toEqual([
    ["A lander at 270", "A rover at 80"],
    ["A rover at 80", "A lander at 270"],
  ]);

  // Another page of the attempt has moved the lander.
  item.responses = {
    ...item.responses,
    [LANDER]: { base: { point: [50, 50] } },
  };
  await item.updateComplete;
  expect(objectsShown(item)).toEqual([
    ["A lander at 20", "A rover at 80"],
    ["A rover at 80", "A lander at 20"],
  ]);
});
