/** The room that a table of statements and an order side by side look for. */
// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";
import { expect, test } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import { partOf, placeInteraction } from "../../placed-item.ts";
import { resizeViewport } from "../../viewport.ts";

/** What a scrollbar takes of the width of a page, on Windows among others. */
const SCROLLBAR_PIXELS = 15;

/** More updates than a component needs to find its form at one width. */
const MANY = 20;

const matchSet = (texts: Readonly<Record<string, string>>, most: number) =>
  `<qti-simple-match-set>${Object.entries(texts)
    .map(
      ([identifier, text]) =>
        `<qti-simple-associable-choice identifier="${identifier}" match-max="${String(most)}">${text}</qti-simple-associable-choice>`,
    )
    .join("")}</qti-simple-match-set>`;

/** player/rendering#Table that brings the scrollbar that takes its room */
test.each([
  [
    "a table of statements",
    "provatia-match-interaction",
    `<qti-match-interaction class="qti-match-tabular" response-identifier="RESPONSE" max-associations="0">${matchSet({ S1: "Mars has two moons" }, 1)}${matchSet({ TRUE: "True", FALSE: "False" }, 0)}</qti-match-interaction>`,
    '<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="directedPair"/>',
    ".room",
    ".table",
  ],
  [
    "an order side by side",
    "provatia-order-interaction",
    `<qti-order-interaction class="qti-orientation-horizontal" response-identifier="RESPONSE"><qti-simple-choice identifier="M">Mercury</qti-simple-choice><qti-simple-choice identifier="V">Venus</qti-simple-choice></qti-order-interaction>`,
    '<qti-response-declaration identifier="RESPONSE" cardinality="ordered" base-type="identifier"/>',
    "ol",
    ".across",
  ],
] as const)(
  "%s that brings the scrollbar that takes its room comes to rest without it, and is back once it has room beside one",
  async (_, tag, body, declaration, part, beside) => {
    await resizeViewport(1280, 896);
    const { component } = await placeInteraction(
      itemMarkup(body, declaration),
      tag,
    );
    const isBeside = () => component.renderRoot.querySelector(beside) !== null;
    component.style.width = "0";
    const needed = partOf(component, part, part).scrollWidth;
    // No engine shows a scrollbar here that takes room.
    let width = needed + SCROLLBAR_PIXELS;
    const layOut = () => {
      component.style.width = `${String(width - (isBeside() ? SCROLLBAR_PIXELS : 0))}px`;
    };
    const requestUpdate = component.requestUpdate.bind(component);
    let updates = 0;
    Object.assign(component, {
      updated: layOut,
      requestUpdate: (...given: Parameters<typeof requestUpdate>) => {
        updates += 1;
        // More would hang the page, as they would a candidate's.
        if (updates < MANY) {
          requestUpdate(...given);
        }
      },
    });
    /** Whether the component stands side by side once at rest. */
    const atRest = async () => {
      updates = 0;
      layOut();
      for (let frame = 0; frame < 4; frame += 1) {
        await new Promise(requestAnimationFrame);
      }
      expect(updates).toBeLessThan(MANY);
      return isBeside();
    };
    expect(await atRest()).toBe(true);
    width -= 1 + SCROLLBAR_PIXELS / 2;
    expect(await atRest()).toBe(false);
    width = needed + SCROLLBAR_PIXELS;
    expect(await atRest()).toBe(true);
  },
);
