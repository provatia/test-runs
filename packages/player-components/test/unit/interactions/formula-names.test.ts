import type { QtiValue, ResponseId } from "@provatia/kernel-client";
import { expect, test } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { accessibleNodes } from "../../accessibility-tree.ts";
import { placeItem } from "../../placed-item.ts";

/** A formula in MathML, with the words its author gives it, if any. */
function math(content: string, alttext = ""): string {
  return `<math xmlns="http://www.w3.org/1998/Math/MathML" alttext="${alttext}">${content}</math>`;
}

const PROMPT = `<qti-prompt>How long is ${math("<msqrt><mn>3</mn></msqrt>")} cm?</qti-prompt>`;
const ROOT = `x = ${math("<msqrt><mn>2</mn></msqrt>")} cm`;
const POWER = "10<sup>2</sup>";
const { answer, association, gapMatch, order } = ENGLISH.strings;

/** The choices "A" and "B" as elements named `tagName`, with `attributes`. */
function choices(tagName: string, attributes = ""): string {
  return `<${tagName} identifier="A"${attributes}>${ROOT}</${tagName}><${tagName} identifier="B"${attributes}>${POWER}</${tagName}>`;
}

/**
 * The nodes that assistive technology is given of an item with the interaction
 * `name`, which holds `content` and has the answer `response`.
 */
async function nodesOf(
  name: string,
  content: string,
  declaration: string,
  response: QtiValue = { base: null },
) {
  const item = placeItem(
    itemMarkup(
      `<qti-${name}-interaction response-identifier="RESPONSE">${content}</qti-${name}-interaction>`,
      `<qti-response-declaration identifier="RESPONSE" ${declaration}/>`,
    ),
  );
  item.responses = { ["RESPONSE" as ResponseId]: response };
  await item.updateComplete;
  return accessibleNodes();
}

/** The names of those of `nodes` that have the role `role`. */
function namesOf(
  nodes: Awaited<ReturnType<typeof nodesOf>>,
  role: string,
): readonly string[] {
  return nodes.filter((node) => node.role === role).map(({ name }) => name);
}

/** player/accessibility#Choices that differ by a formula */
test.each<{
  readonly interaction: string;
  readonly content: string;
  readonly declaration: string;
  readonly response?: QtiValue;
  readonly names: Readonly<Record<string, readonly string[]>>;
}>([
  {
    interaction: "choice",
    content: PROMPT + choices("qti-simple-choice"),
    declaration: 'cardinality="single" base-type="identifier"',
    names: { radiogroup: ["How long is √3 cm?"], radio: ["x = √2 cm", "10²"] },
  },
  {
    interaction: "associate",
    content: PROMPT + choices("qti-simple-associable-choice", ' match-max="1"'),
    declaration: 'cardinality="multiple" base-type="pair"',
    response: { list: { pair: [["A", "B"]] } },
    names: {
      group: ["How long is √3 cm?"],
      button: [
        "x = √2 cm",
        "10²",
        `${association.remove} x = √2 cm ${association.joint} 10²`,
      ],
    },
  },
  {
    interaction: "match",
    content: `${PROMPT}<qti-simple-match-set>${choices("qti-simple-associable-choice", ' match-max="1"')}</qti-simple-match-set><qti-simple-match-set>${choices("qti-simple-associable-choice", ' match-max="1"').replaceAll('identifier="', 'identifier="T')}</qti-simple-match-set>`,
    declaration: 'cardinality="multiple" base-type="directedPair"',
    names: {
      group: ["How long is √3 cm?"],
      radiogroup: ["x = √2 cm", "10²"],
      radio: ["x = √2 cm", "10²", "x = √2 cm", "10²"],
    },
  },
  {
    interaction: "order",
    content: PROMPT + choices("qti-simple-choice"),
    declaration: 'cardinality="ordered" base-type="identifier"',
    response: { list: { identifier: ["A", "B"] } },
    names: {
      button: [
        answer.clear,
        `${order.up} x = √2 cm`,
        `${order.down} x = √2 cm`,
        `${order.up} 10²`,
        `${order.down} 10²`,
      ],
    },
  },
  {
    interaction: "gap-match",
    content: `${PROMPT}${choices("qti-gap-text", ' match-max="1"')}<p>The side is <qti-gap identifier="G"/> and the area <qti-gap identifier="H"/>.</p>`,
    declaration: 'cardinality="multiple" base-type="directedPair"',
    response: { list: { directedPair: [["A", "G"]] } },
    names: {
      button: [
        "x = √2 cm",
        "10²",
        `${answer.place(1, 2)} x = √2 cm`,
        `${answer.place(2, 2)} ${gapMatch.empty}`,
      ],
    },
  },
  {
    interaction: "hottext",
    content: `${PROMPT}<p>The side is <qti-hottext identifier="A">${ROOT}</qti-hottext>, the area <qti-hottext identifier="B">${POWER}</qti-hottext>.</p>`,
    declaration: 'cardinality="single" base-type="identifier"',
    names: { radio: ["x = √2 cm", "10²"] },
  },
  {
    interaction: "inline-choice",
    content: `<qti-label>${ROOT}</qti-label><qti-inline-choice identifier="A">yes</qti-inline-choice>`,
    declaration: 'cardinality="single" base-type="identifier"',
    names: { combobox: ["x = √2 cm"] },
  },
  {
    interaction: "extended-text",
    content: PROMPT,
    declaration: 'cardinality="single" base-type="string"',
    names: { textbox: ["How long is √3 cm?"] },
  },
])(
  "what the $interaction interaction names by content is named with the formulas of it",
  async ({ interaction, content, declaration, response, names }) => {
    const nodes = await nodesOf(interaction, content, declaration, response);
    for (const [role, expected] of Object.entries(names)) {
      expect(namesOf(nodes, role)).toEqual(expected);
    }
    // A formula with a name of its own is read as that alone.
    expect(new Set(namesOf(nodes, "MathMLMath"))).toEqual(new Set([""]));
  },
);

/**
 * player/accessibility#Choices that differ by the alphabet of a letter
 * player/accessibility#Choice that states its language in lang alone
 */
test.each([
  { interaction: "choice", tagName: "qti-simple-choice", role: "radio" },
  {
    interaction: "inline-choice",
    tagName: "qti-inline-choice",
    role: "option",
  },
])(
  "a letter of another alphabet of mathematics is named by it in the $interaction interaction, in the language of the choice",
  async ({ interaction, tagName, role }) => {
    const plain = math("<mi>v</mi>");
    const bold = math('<mi mathvariant="bold">v</mi>');
    const nodes = await nodesOf(
      interaction,
      [
        `>${plain}`,
        `>${bold}`,
        `>the speed ${bold}`,
        ` xml:lang="id">${bold}`,
        ` lang="id">${bold}`,
        ` xml:lang="de">${bold}`,
      ]
        .map(
          (choice, index) =>
            `<${tagName} identifier="C${String(index)}"${choice}</${tagName}>`,
        )
        .join(""),
      'cardinality="single" base-type="identifier"',
    );
    expect(namesOf(nodes, role).slice(-6)).toEqual([
      "v",
      "bold v",
      "the speed bold v",
      "v tebal",
      "v tebal",
      "𝐯",
    ]);
  },
);

test("the name keeps the words that the author gives a formula, a part, or a choice, leaves out what is hidden, and keeps lines apart", async () => {
  const nodes = await nodesOf(
    "choice",
    [
      `about ${math("<mfrac><mn>1</mn><mn>2</mn></mfrac>", "one half")}`,
      `<span aria-label="t, p, a">TPA</span> ${POWER}`,
      `<span aria-hidden="true">*</span>${POWER}`,
      `x = 10<sup>2</sup><br/>y = 1`,
      `<p>x = 10<sup>2</sup></p><p>y = 1</p>`,
    ]
      .map(
        (content, index) =>
          `<qti-simple-choice identifier="C${String(index)}">${content}</qti-simple-choice>`,
      )
      .concat(
        `<qti-simple-choice identifier="D" aria-label="ten squared">${POWER}</qti-simple-choice>`,
      )
      .join(""),
    'cardinality="single" base-type="identifier"',
  );
  expect(namesOf(nodes, "radio")).toEqual([
    "about one half",
    "t, p, a 10²",
    "10²",
    "x = 10² y = 1",
    "x = 10² y = 1",
    "ten squared",
  ]);
});

/** player/accessibility#Screen reader suppression */
test("a prompt with formulas is named without what it keeps from a screen reader", async () => {
  const parts = ["screen-reader", "all", "computer-read-aloud"].map(
    (suppressed, index) =>
      `<span data-qti-suppress-tts="${suppressed}">${String(index + 1)}${math("<msqrt><mn>2</mn></msqrt>")}</span>`,
  );
  const nodes = await nodesOf(
    "choice",
    `<qti-prompt>Which is ${POWER}? ${parts.join(" ")}</qti-prompt>${choices("qti-simple-choice")}`,
    'cardinality="single" base-type="identifier"',
  );
  expect(namesOf(nodes, "radiogroup")).toEqual(["Which is 10²? 3√2"]);
});
