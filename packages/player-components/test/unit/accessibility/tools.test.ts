import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { expect, test } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import { readPnpDocument } from "../../../src/accessibility/pnp-document.ts";
import { announcedTools } from "../../../src/index.ts";

/** The name, calculator type, and materials' names of each tool of `tools`. */
function summary(tools: ReturnType<typeof announcedTools>) {
  return tools.map((tool) => [
    tool.name,
    tool.calculatorType,
    tool.materials.map(
      (material) =>
        new DOMParser().parseFromString(material, "application/xml")
          .documentElement.localName,
    ),
  ]);
}

test("the on-screen tools the PNP document activates or offers are announced, but the glossary, which catalog cards serve, and the notes, which the item renderer serves", () => {
  const tools = announcedTools(
    {
      active: ["calculator-on-screen", "glossary-on-screen"],
      offered: ["note-taking-on-screen", "thesaurus-on-screen", "line-reader"],
      prohibited: ["dictionary-on-screen"],
    },
    readPnpDocument(
      pnpDocument('<calculator-on-screen calculator-type="graphing"/>'),
    ),
    undefined,
  );
  expect(summary(tools)).toEqual([
    ["calculator", "graphing", []],
    ["thesaurus", undefined, []],
  ]);
});

test("the companion materials of the item are announced, but for those of another namespace, and a calculator that the PNP document names too once, of the PNP document's type", () => {
  const markup = itemMarkup(
    "<p>Measure the angle.</p>",
    '<qti-companion-materials-info><qti-calculator><qti-calculator-type>basic</qti-calculator-type></qti-calculator><qti-protractor><qti-description>A protractor</qti-description></qti-protractor><qti-digital-material label="Map"><qti-file-href>map.pdf</qti-file-href></qti-digital-material><qti-digital-material label="Table"><qti-file-href>table.pdf</qti-file-href></qti-digital-material><compass xmlns="https://example.org/materials"/></qti-companion-materials-info>',
  );
  expect(
    summary(
      announcedTools(
        { active: [], offered: [], prohibited: [] },
        readPnpDocument(undefined),
        markup,
      ),
    ),
  ).toEqual([
    ["calculator", "basic", ["qti-calculator"]],
    ["protractor", undefined, ["qti-protractor"]],
    [
      "digital-material",
      undefined,
      ["qti-digital-material", "qti-digital-material"],
    ],
  ]);
  expect(
    summary(
      announcedTools(
        { active: ["calculator-on-screen"], offered: [], prohibited: [] },
        readPnpDocument(
          pnpDocument('<calculator-on-screen calculator-type="scientific"/>'),
        ),
        markup,
      ),
    )[0],
  ).toEqual(["calculator", "scientific", ["qti-calculator"]]);
});
