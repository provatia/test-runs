import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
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
  ["table", `<table><tbody><tr>${row(8)}</tr></tbody></table>`],
  ["pre", `<pre>${"let rain = 12; ".repeat(9)}</pre>`],
  ["math", mean(12, 'display="block"')],
  ["math", `<p>The mean is ${mean(12)} in all.</p>`],
])(
  "a %s wider than a phone leaves the page as wide as the screen, says that it goes on, and scrolls by the arrow keys",
  async (selector, content) => {
    await resizeViewport(360, 696);
    const item = placeItem(itemMarkup(content));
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
