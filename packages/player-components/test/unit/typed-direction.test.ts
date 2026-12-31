/** The direction of what a candidate writes, whatever the language around it. */
import type { ResponseId } from "@provatia/kernel-client";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../samples/items.ts";
import { partOf, placeInteraction } from "../placed-item.ts";

const ENTRY =
  '<p><qti-text-entry-interaction response-identifier="RESPONSE"/></p>';
const EXTENDED =
  '<qti-extended-text-interaction response-identifier="RESPONSE"/>';
const DECLARATION =
  '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>';

/** An item in `language` with `body`, whose response is a string. */
const inLanguage = (language: string, body: string) =>
  itemMarkup(body, DECLARATION).replace(
    "<qti-assessment-item ",
    `<qti-assessment-item xml:lang="${language}" `,
  );

/** What a candidate writes in a question in a language, and how it runs. */
const WRITTEN = [
  ["id", "", "ltr"],
  ["id", "هذا كتاب.", "rtl"],
  ["id", "Kata كتاب berarti buku.", "ltr"],
  ["ar", "", "rtl"],
  ["ar", "-5", "rtl"],
  ["ar", "DNA هو الحمض النووي.", "rtl"],
  ["ar", "The word is book.", "ltr"],
] as const;

/**
 * player/rendering#Arabic answer to an Indonesian question
 * player/rendering#Arabic answer that begins with a Latin word
 * player/rendering#Field of an Arabic question before a word is written
 */
test.each(WRITTEN)(
  "in a question in %s the answer “%s” is written, and read, in the direction %s",
  async (language, text, direction) => {
    for (const [body, tag, selector] of [
      [ENTRY, "provatia-text-entry-interaction", "input"],
      [EXTENDED, "provatia-extended-text-interaction", "textarea"],
    ] as const) {
      const { component } = await placeInteraction(
        inLanguage(language, body),
        tag,
      );
      const field = partOf(component, selector, "field");
      if (text !== "") {
        await userEvent.fill(field, text);
      }
      await component.updateComplete;
      expect(getComputedStyle(field).direction).toBe(direction);
    }
    if (text !== "") {
      const { component } = await placeInteraction(
        inLanguage(language, EXTENDED),
        "provatia-extended-text-interaction",
        {
          responses: { ["RESPONSE" as ResponseId]: { base: { string: text } } },
          readOnly: true,
        },
      );
      const answer = partOf(component, '[part="answer"]', "answer");
      expect(answer.textContent.trim()).toBe(text);
      expect(getComputedStyle(answer).direction).toBe(direction);
    }
  },
);
