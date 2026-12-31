import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { ResponseChangedEvent } from "../../../src/index.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { bodyRoot, placeItem } from "../../placed-item.ts";
import { resizeViewport } from "../../viewport.ts";

const MATHML = "http://www.w3.org/1998/Math/MathML";

/** A row of `columns` cells, which hold as many years. */
function row(columns: number): string {
  return Array.from(
    { length: columns },
    (_, index) => `<td>Rainfall in ${String(2015 + index)}</td>`,
  ).join("");
}

/** A mean of `terms` numbers, no part of which a browser breaks a line at. */
function mean(terms: number, attributes = ""): string {
  const sum = Array.from({ length: terms }, () => "<mn>1000</mn>").join(
    "<mo>+</mo>",
  );
  return `<math xmlns="${MATHML}" ${attributes}><mfrac><mrow>${sum}</mrow><mn>${String(terms)}</mn></mfrac></math>`;
}

/** The markup of an item that asks `choice` of A, B, and C. */
function choosing(
  begin: string,
  choice: (identifier: string) => string,
  end: string,
  baseType = "identifier",
): string {
  return itemMarkup(
    `${begin}${["A", "B", "C"].map(choice).join("")}${end}`,
    `<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="${baseType}"/>`,
  );
}

/** An item that asks to choose one of three answers that hold `content`. */
const ASKING = {
  choice: (content: string) =>
    choosing(
      '<qti-choice-interaction response-identifier="RESPONSE" max-choices="1">',
      (identifier) =>
        `<qti-simple-choice identifier="${identifier}">${content}</qti-simple-choice>`,
      "</qti-choice-interaction>",
    ),
  gap: (content: string) =>
    choosing(
      '<qti-gap-match-interaction response-identifier="RESPONSE" max-associations="1">',
      (identifier) =>
        `<qti-gap-text identifier="${identifier}" match-max="1">${content}</qti-gap-text>`,
      '<p>The mean is <qti-gap identifier="G"/>.</p></qti-gap-match-interaction>',
      "directedPair",
    ),
  match: (content: string) =>
    choosing(
      '<qti-match-interaction response-identifier="RESPONSE" max-associations="1"><qti-simple-match-set><qti-simple-associable-choice identifier="S" match-max="1">Rain</qti-simple-associable-choice></qti-simple-match-set><qti-simple-match-set>',
      (identifier) =>
        `<qti-simple-associable-choice identifier="${identifier}" match-max="1">${content}</qti-simple-associable-choice>`,
      "</qti-simple-match-set></qti-match-interaction>",
      "directedPair",
    ),
  hottext: (content: string) =>
    choosing(
      '<qti-hottext-interaction response-identifier="RESPONSE" max-choices="1"><p>',
      (identifier) =>
        `<qti-hottext identifier="${identifier}">${content}</qti-hottext> `,
      "</p></qti-hottext-interaction>",
    ),
};

/** The region of the content that `selector` finds in the body of `item`. */
function regionOf(item: HTMLElement, selector: string) {
  const content = bodyRoot(item).querySelector(selector);
  const wide = content?.closest("provatia-wide-content");
  const region = wide?.shadowRoot?.querySelector<HTMLElement>("#region");
  if (!content || !wide || !region) {
    throw new Error(`the item shows no ${selector} in a region`);
  }
  return {
    content,
    region,
    /** What stands beneath it, by which a screen reader names it. */
    said: () =>
      wide.shadowRoot?.getElementById(
        region.getAttribute("aria-labelledby") ?? "none",
      )?.textContent,
  };
}

/** player/rendering#Table beside a question */
test("a table of ten columns in a passage lies beneath no part of the question beside it, and scrolls to its last column", async () => {
  await resizeViewport(1024, 768);
  const item = placeItem(itemMarkup("<p>Which year had the most rain?</p>"));
  item.stimuli = [
    {
      identifier: "S1",
      markup: `<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="S1" title="Rain"><qti-stimulus-body><table><tbody><tr>${row(10)}</tr></tbody></table></qti-stimulus-body></qti-assessment-stimulus>`,
    },
  ];
  await item.updateComplete;
  const passage = item.shadowRoot?.querySelector('[part="stimuli"]');
  const wide = [...(passage?.querySelectorAll("*") ?? [])]
    .map((part) => part.shadowRoot?.querySelector("provatia-wide-content"))
    .find((found) => found != null);
  const region = wide?.shadowRoot?.querySelector("#region");
  const last = wide?.querySelector("td:last-child");
  if (passage == null || region == null || last == null) {
    throw new Error("the passage shows no table in a region");
  }
  await expect.poll(() => region.getAttribute("role")).toBe("region");
  const { right } = passage.getBoundingClientRect();
  expect(region.getBoundingClientRect().right).toBeLessThanOrEqual(right);
  region.scrollLeft = region.scrollWidth;
  expect(last.getBoundingClientRect().right).toBeLessThanOrEqual(right + 1);
});

/** player/rendering#Table on a phone */
test.each([
  [
    "a table",
    "table",
    itemMarkup(`<table><tbody><tr>${row(8)}</tr></tbody></table>`),
  ],
  ["code", "pre", itemMarkup(`<pre>${"let rain = 12; ".repeat(9)}</pre>`)],
  ["a formula", "math", itemMarkup(mean(12, 'display="block"'))],
  [
    "a formula in a sentence",
    "math",
    itemMarkup(`<p>The mean is ${mean(12)} in all.</p>`),
  ],
  ["a formula in a choice", "math", ASKING.choice(mean(12))],
  ["a formula in the choice of a gap", "math", ASKING.gap(mean(12))],
  ["a formula to match", "math", ASKING.match(mean(12))],
])(
  "%s wider than a phone leaves the page as wide as the screen, says that it goes on, and scrolls by the arrow keys",
  async (_, selector, markup) => {
    await resizeViewport(360, 696);
    const item = placeItem(markup);
    await item.updateComplete;
    const { region, said } = regionOf(item, selector);
    await expect.poll(said).toBe(ENGLISH.strings.item.wide);
    expect(document.documentElement.scrollWidth).toBe(360);
    region.focus();
    expect(region.matches(":focus")).toBe(true);
    await userEvent.keyboard("{ArrowRight}{ArrowRight}{ArrowRight}");
    await expect.poll(() => region.scrollLeft).toBeGreaterThan(20);
  },
);

/** player/rendering#Long formula in an answer to choose */
test.each(["match", "hottext"] as const)(
  "the arrow keys scroll a wide formula in an answer of a %s question, and answer nothing",
  async (kind) => {
    await resizeViewport(360, 696);
    const item = placeItem(ASKING[kind](mean(12)));
    await item.updateComplete;
    const given: unknown[] = [];
    item.addEventListener(ResponseChangedEvent.type, ({ value }) => {
      given.push(value);
    });
    const { region, said } = regionOf(item, "math");
    await expect.poll(said).toBe(ENGLISH.strings.item.wide);
    region.focus();
    await userEvent.keyboard("{ArrowRight}{ArrowRight}");
    await expect.poll(() => region.scrollLeft).toBeGreaterThan(20);
    await userEvent.keyboard("{ArrowDown}{ArrowUp}{ArrowLeft}");
    expect(region.matches(":focus")).toBe(true);
    expect(given).toEqual([]);
  },
);

/** player/rendering#Long formula in running text */
test("a formula in a sentence stands in it once its column is wide enough, and scrolls again once the phone is turned back", async () => {
  await resizeViewport(360, 696);
  const item = placeItem(
    itemMarkup(
      `<p>The mean is ${mean(12)} in all.</p><table><tbody><tr>${row(2)}</tr></tbody></table>`,
    ),
  );
  await item.updateComplete;
  const formula = regionOf(item, "math");
  const table = regionOf(item, "table");
  await expect.poll(formula.said).toBe(ENGLISH.strings.item.wide);
  expect(table.region.hasAttribute("tabindex")).toBe(false);
  // The first sizes have then been seen.
  await new Promise(requestAnimationFrame);
  await new Promise(requestAnimationFrame);
  await resizeViewport(1280, 696);
  await expect.poll(formula.said).toBeUndefined();
  expect(formula.region.hasAttribute("tabindex")).toBe(false);
  expect(getComputedStyle(formula.region).display).toBe("inline");
  // It reads as one line with the words around it.
  const { height } = formula.content.getBoundingClientRect();
  const paragraph = bodyRoot(item).querySelector("p")?.getBoundingClientRect();
  expect(paragraph?.height).toBeLessThan(height * 2);
  await resizeViewport(360, 696);
  await expect.poll(formula.said).toBe(ENGLISH.strings.item.wide);
});

/** player/rendering#Numbers beside each other */
test("a table of the content has a line around each cell and room within it, and one that only places its content has neither", async () => {
  const item = placeItem(
    itemMarkup(
      `<table><tbody><tr>${row(2)}</tr></tbody></table><table role="presentation"><tbody><tr>${row(2)}</tr></tbody></table>`,
    ),
  );
  await item.updateComplete;
  const looks = [...bodyRoot(item).querySelectorAll("td:last-child")].map(
    (cell) => {
      const { borderInlineStartStyle, paddingInlineStart } =
        getComputedStyle(cell);
      return [borderInlineStartStyle, paddingInlineStart];
    },
  );
  expect(looks).toEqual([
    ["solid", "8px"],
    ["none", "1px"],
  ]);
});
