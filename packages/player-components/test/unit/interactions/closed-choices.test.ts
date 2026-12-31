/** How the choices look that a candidate presses, once the question is closed. */
import { expect, test } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import { placeInteraction } from "../../placed-item.ts";
import { resizeViewport } from "../../viewport.ts";

/** A match set of `choices`, each its words by its identifier. */
function matchSet(
  choices: Readonly<Record<string, string>>,
  most: number,
): string {
  return `<qti-simple-match-set>${Object.entries(choices)
    .map(
      ([identifier, text]) =>
        `<qti-simple-associable-choice identifier="${identifier}" match-max="${String(most)}">${text}</qti-simple-associable-choice>`,
    )
    .join("")}</qti-simple-match-set>`;
}

/** Two statements to judge, each with `most` answers, of the class `style`. */
function statements(style: string, most: number): string {
  return `<qti-match-interaction class="${style}" response-identifier="RESPONSE" max-associations="0">${matchSet({ S1: "Mars has two moons", S2: "Mars has rings" }, most)}${matchSet({ TRUE: "True", FALSE: "False" }, 0)}</qti-match-interaction>`;
}

/** Each kind of choice, with an answer that leaves some of them unchosen. */
const KINDS = [
  {
    kind: "a match in rows",
    tagName: "provatia-match-interaction",
    look: ".provatia-pick",
    body: statements("", 1),
    baseType: "directedPair",
    pair: ["S1", "TRUE"],
  },
  {
    kind: "a table with one answer to a row",
    tagName: "provatia-match-interaction",
    look: ".provatia-mark",
    body: statements("qti-match-tabular", 1),
    baseType: "directedPair",
    pair: ["S1", "TRUE"],
  },
  {
    kind: "a table with several answers to a row",
    tagName: "provatia-match-interaction",
    look: ".provatia-mark",
    body: statements("qti-match-tabular", 2),
    baseType: "directedPair",
    pair: ["S1", "TRUE"],
  },
  {
    kind: "an associate interaction",
    tagName: "provatia-associate-interaction",
    look: ".provatia-pick",
    body: `<qti-associate-interaction response-identifier="RESPONSE" max-associations="0">${["Mars", "Phobos", "Io"].map((name) => `<qti-simple-associable-choice identifier="${name}" match-max="1">${name}</qti-simple-associable-choice>`).join("")}</qti-associate-interaction>`,
    baseType: "pair",
    pair: ["Mars", "Phobos"],
  },
  {
    kind: "a gap match interaction",
    tagName: "provatia-gap-match-interaction",
    look: ".provatia-pick",
    body: '<qti-gap-match-interaction response-identifier="RESPONSE" max-associations="0"><qti-gap-text identifier="G1" match-max="1">Deimos</qti-gap-text><qti-gap-text identifier="G2" match-max="1">Phobos</qti-gap-text><p>The larger moon is <qti-gap identifier="GAP1"/>.</p></qti-gap-match-interaction>',
    baseType: "directedPair",
    pair: ["G1", "GAP1"],
  },
] as const;

/** player/accessibility#Look of a closed question */
test.each(KINDS)(
  "the choices of $kind look in a closed question as they did before",
  async ({ tagName, look, body, baseType, pair }) => {
    await resizeViewport(1024, 768);
    const responses = { RESPONSE: { list: { [baseType]: [pair] } } };
    const looksWhere = async (readOnly: boolean): Promise<string[]> => {
      const { component } = await placeInteraction(
        itemMarkup(
          body,
          `<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="${baseType}"/>`,
        ),
        tagName,
        { responses, readOnly },
      );
      const choices = () => [
        ...(component.shadowRoot?.querySelectorAll(look) ?? []),
      ];
      // A table comes once its room is measured.
      await expect.poll(choices).not.toEqual([]);
      return choices().map((choice) => {
        const { backgroundColor, borderColor, borderWidth, color } =
          getComputedStyle(choice);
        return [backgroundColor, borderColor, borderWidth, color].join(" ");
      });
    };
    const open = await looksWhere(false);
    expect(new Set(open).size).toBeGreaterThan(1);
    expect(await looksWhere(true)).toEqual(open);
  },
);
