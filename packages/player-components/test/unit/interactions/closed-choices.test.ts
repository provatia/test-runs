/** How the choices look that a candidate presses, once the question is closed. */
import { beforeEach, expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { placeInteraction } from "../../placed-item.ts";
import { standInImages } from "../../stand-in-images.ts";
import { resizeViewport } from "../../viewport.ts";

/** Sizes the page, and takes a pointer that a test left off the choices. */
beforeEach(async () => {
  await resizeViewport(1024, 768);
  await userEvent.hover(document.documentElement, {
    position: { x: 1000, y: 750 },
  });
});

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

/** The picture of three moons, with a hotspot of `tagName` on each. */
function moons(tagName: string, attributes = ""): string {
  return `<img src="/moons.svg" alt="Three moons" width="400" height="200"/>${["Io", "Europa", "Ganymede"].map((name, index) => `<${tagName} identifier="${name}" shape="circle" coords="${String(100 * (index + 1))},100,30" hotspot-label="${name}" ${attributes}/>`).join("")}`;
}

/**
 * Each kind of hotspot, with an answer, and those that the answer leaves
 * unavailable while the question is open.
 */
const PICTURES = [
  {
    kind: "a hotspot interaction",
    tagName: "provatia-hotspot-interaction",
    body: `<qti-hotspot-interaction response-identifier="RESPONSE" max-choices="2">${moons("qti-hotspot-choice")}</qti-hotspot-interaction>`,
    declared: 'cardinality="multiple" base-type="identifier"',
    response: { list: { identifier: ["Io", "Europa"] } },
    refused: ["Ganymede"],
  },
  {
    kind: "a graphic order interaction",
    tagName: "provatia-graphic-order-interaction",
    body: `<qti-graphic-order-interaction response-identifier="RESPONSE" min-choices="1" max-choices="2">${moons("qti-hotspot-choice")}</qti-graphic-order-interaction>`,
    declared: 'cardinality="ordered" base-type="identifier"',
    response: { list: { identifier: ["Io", "Europa"] } },
    refused: ["Ganymede"],
  },
  {
    kind: "a graphic associate interaction",
    tagName: "provatia-graphic-associate-interaction",
    body: `<qti-graphic-associate-interaction response-identifier="RESPONSE" max-associations="0">${moons("qti-associable-hotspot", 'match-max="1"')}</qti-graphic-associate-interaction>`,
    declared: 'cardinality="multiple" base-type="pair"',
    response: { list: { pair: [["Io", "Europa"]] } },
    refused: ["Io", "Europa"],
  },
  {
    kind: "a graphic gap match interaction",
    tagName: "provatia-graphic-gap-match-interaction",
    body: `<qti-graphic-gap-match-interaction response-identifier="RESPONSE" max-associations="0"><qti-gap-text identifier="ICE" match-max="0">Ice</qti-gap-text>${moons("qti-associable-hotspot", 'match-max="1"')}</qti-graphic-gap-match-interaction>`,
    declared: 'cardinality="multiple" base-type="directedPair"',
    response: { list: { directedPair: [["ICE", "Europa"]] } },
    refused: [],
  },
] as const;

/** player/accessibility#Look of a closed question on a picture */
test.each(PICTURES)(
  "the hotspots of $kind look in a closed question as they did before",
  async ({ tagName, body, declared, response, refused }) => {
    const responses = { RESPONSE: response };
    const looksWhere = async (readOnly: boolean) => {
      const { component } = await placeInteraction(
        itemMarkup(
          body,
          `<qti-response-declaration identifier="RESPONSE" ${declared}/>`,
        ),
        tagName,
        { responses, readOnly },
      );
      await standInImages(component);
      const hotspots = [
        ...(component.shadowRoot?.querySelectorAll<SVGElement>(".hotspot") ??
          []),
      ];
      return hotspots.map((hotspot) => {
        const line = hotspot.querySelector(".line");
        if (line === null) {
          throw new Error("a hotspot has no line");
        }
        const { stroke, strokeDasharray, strokeWidth } = getComputedStyle(line);
        return {
          name: hotspot.dataset["choiceIdentifier"],
          isDashed: strokeDasharray !== "none",
          line: [stroke, strokeDasharray, strokeWidth].join(" "),
        };
      });
    };
    const open = await looksWhere(false);
    expect(open).toHaveLength(3);
    expect(
      open.filter(({ isDashed }) => isDashed).map(({ name }) => name),
    ).toEqual(refused);
    expect(await looksWhere(true)).toEqual(open);
  },
);
