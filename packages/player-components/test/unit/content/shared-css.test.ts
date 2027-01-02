import { expect, onTestFinished, test } from "vitest";
import { page } from "vitest/browser";

import * as ITEM_STORIES from "../../../gallery/item.stories.ts";
import { itemMarkup } from "../../../samples/items.ts";
import {
  INPUT_WIDTHS,
  SHARED_CSS,
} from "../../../src/content/later-shared-css.ts";
import {
  FIRST_SHARED_CSS,
  namesLaterClass,
} from "../../../src/content/shared-css.ts";
import { bodyRoot, placeItem } from "../../placed-item.ts";
import { DEFAULT_VIEWPORT, resizeViewport } from "../../viewport.ts";

/** A class of the shared vocabulary, with the declarations of its rule. */
interface ClassRule {
  readonly name: string;
  readonly style: CSSStyleDeclaration;
}

/** Every rule of the shared CSS. */
const RULES = [FIRST_SHARED_CSS, SHARED_CSS, INPUT_WIDTHS];

/** The layout classes, whose rules depend on the row around a column. */
const LAYOUT_CLASS = /^qti-layout-(?:row|col\d+|offset\d+)$/;

/**
 * The classes of `styles` that a rule selects alone, such as
 * `.qti-margin-3`, each with its declarations.
 */
function classRules(styles: { readonly cssText: string }): ClassRule[] {
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(styles.cssText);
  return [...sheet.cssRules]
    .filter((rule) => rule instanceof CSSStyleRule)
    .flatMap((rule) =>
      rule.selectorText
        .split(", ")
        .filter((selector) => /^\.[\w-]+$/.test(selector))
        .map((selector) => ({ name: selector.slice(1), style: rule.style })),
    );
}

/**
 * Whether the computed values `shown` and `expected` are the same, a length
 * in CSS pixels within a fiftieth of a pixel: CSS Object Model serialises
 * a percentage of a rule, such as 66.666667%, to fewer digits, which the
 * reference element's style then holds.
 */
function isSameValue(shown: string, expected: string): boolean {
  const pixels = /^(-?[\d.]+)px$/;
  const [, shownPixels] = pixels.exec(shown) ?? [];
  const [, expectedPixels] = pixels.exec(expected) ?? [];
  return shownPixels !== undefined && expectedPixels !== undefined
    ? Math.abs(Number(shownPixels) - Number(expectedPixels)) < 0.02
    : shown === expected;
}

/** Every class `styles` names, in any selector. */
function namedClasses(styles: { readonly cssText: string }): Set<string> {
  return new Set(
    Array.from(
      styles.cssText.matchAll(/\.(qti-[\w-]+)/g),
      ([, name]) => name ?? "",
    ),
  );
}

/**
 * The item renderer showing `body` beside the stimulus `stimulus` and under
 * the rubric block `rubricBlock`, when given, and the shadow root of its
 * body, once rendered.
 */
async function render(body: string, stimulus?: string, rubricBlock?: string) {
  const item = placeItem(itemMarkup(body));
  item.stimuli =
    stimulus === undefined ? [] : [{ identifier: "passage", markup: stimulus }];
  item.rubricBlocks = rubricBlock === undefined ? [] : [rubricBlock];
  await item.updateComplete;
  return bodyRoot(item);
}

/** The element of `root` with the id `id`. */
function byId(root: DocumentFragment, id: string): HTMLElement {
  const element = root.getElementById(id);
  if (element === null) {
    throw new Error(`nothing shows ${id}`);
  }
  return element;
}

test("every class of the shared CSS presents content in the item body as its rule declares", async () => {
  const rules = RULES.flatMap(classRules);
  const root = await render(
    `<div>${rules
      .map(
        ({ name }, index) =>
          `<div id="shown-${String(index)}" class="${name}">Mars</div>`,
      )
      .join("")}</div>`,
  );
  const mismatches = rules.flatMap(({ name, style }, index) => {
    const shown = byId(root, `shown-${String(index)}`);
    // An element beside it, in the same context, holding the declarations
    // of the rule as its own style, computes what the class must give.
    const reference = document.createElement("div");
    reference.style.cssText = style.cssText;
    reference.textContent = "Mars";
    shown.after(reference);
    const expected = getComputedStyle(reference);
    const computed = getComputedStyle(shown);
    const differing = [...style]
      .filter(
        (property) =>
          !isSameValue(
            computed.getPropertyValue(property),
            expected.getPropertyValue(property),
          ),
      )
      .map((property) => `${name} ${property}`);
    reference.remove();
    return differing;
  });
  expect(mismatches).toEqual([]);
  const checked = new Set(rules.map(({ name }) => name));
  expect(
    [...namedClasses(SHARED_CSS)].filter(
      (name) =>
        !checked.has(name) &&
        !LAYOUT_CLASS.test(name) &&
        name !== "qti-float-clearfix",
    ),
  ).toEqual([]);
});

test("every class of the shared CSS is on an element of a story of the item renderer, which the visual tests show", async () => {
  const shown = new Set<string>();
  for (const story of Object.values(ITEM_STORIES)) {
    const root = await render(story.args?.body ?? "");
    for (const element of root.querySelectorAll("[class]")) {
      for (const name of element.classList) {
        shown.add(name);
      }
    }
    document.body.replaceChildren();
  }
  expect(
    RULES.flatMap((rules) => [...namedClasses(rules)]).filter(
      (name) => !shown.has(name),
    ),
  ).toEqual([]);
});

test("content of any class whose rules load later asks for them", () => {
  const paragraph = document.createElement("p");
  const later = [SHARED_CSS, INPUT_WIDTHS].flatMap((rules) => [
    ...namedClasses(rules),
  ]);
  expect(later).toContain("qti-align-center");
  expect(
    later.filter((name) => {
      paragraph.className = `mars ${name}`;
      return !namesLaterClass([paragraph]);
    }),
  ).toEqual([]);
});

test("the lines of an answer, a class of its interaction alone, ask for no rules", () => {
  const interaction = document.createElement("qti-extended-text-interaction");
  interaction.className = "qti-height-lines-6";
  expect(namesLaterClass([interaction])).toBe(false);
});

test("the classes take the values of the shared vocabulary", async () => {
  const root = await render(
    `<div class="qti-width-96">
      <p id="margin" class="qti-margin-3">Mars</p>
      <p id="padding" class="qti-padding-x-5">Mars</p>
      <p id="width" class="qti-width-1-4">Mars</p>
      <p id="indent" class="qti-text-indent-4">Mars</p>
      <ol id="list" class="qti-list-style-type-upper-roman"><li>Mars</li></ol>
      <p id="hidden" class="qti-hidden">Mars</p>
      <p id="horizontal" class="qti-writing-mode-vertical-tb">Mars</p>
      <p id="clear" class="qti-float-clear-both">Mars</p>
      <p id="italic" class="qti-italic">Mars</p>
    </div>`,
  );
  const style = (id: string) => getComputedStyle(byId(root, id));
  expect(style("margin").marginTop).toBe("16px");
  expect(style("padding").paddingLeft).toBe("48px");
  expect(style("width").width).toBe("96px");
  expect(style("indent").textIndent).toBe("16px");
  expect(style("list").listStyleType).toBe("upper-roman");
  expect(style("hidden").display).toBe("none");
  expect(style("horizontal").writingMode).toBe("horizontal-tb");
  expect(style("clear").clear).toBe("both");
  expect(style("italic").fontStyle).toBe("italic");
});

test("a hidden text stays hidden whatever display its other class asks for", async () => {
  const displays = [...namedClasses(SHARED_CSS)].filter((name) =>
    name.startsWith("qti-display-"),
  );
  expect(displays).toContain("qti-display-block");
  const root = await render(
    displays
      .map((name) => `<p id="${name}" class="qti-hidden ${name}">Mars</p>`)
      .join(""),
  );
  expect(
    displays.filter(
      (name) => getComputedStyle(byId(root, name)).display !== "none",
    ),
  ).toEqual([]);
});

test("a gap that is a column of a layout keeps the height of a target", async () => {
  const root = await render(
    `<qti-gap-match-interaction response-identifier="RESPONSE" max-associations="2">
      <qti-gap-text identifier="M" match-max="2">Mars</qti-gap-text>
      <p>The red one is <qti-gap id="inline" identifier="G1"/></p>
      <p class="qti-layout-row"><qti-gap id="column" class="qti-layout-col6" identifier="G2"/></p>
    </qti-gap-match-interaction>`,
  );
  const [inline, column] = ["inline", "column"].map((id) =>
    getComputedStyle(byId(root, id)),
  );
  expect(column?.boxSizing).toBe("border-box");
  expect(column?.minHeight).toBe(inline?.minHeight);
});

test("a container of the class qti-float-clearfix holds the floats inside it", async () => {
  const root = await render(
    `<div id="container" class="qti-float-clearfix"><div class="qti-float-left qti-height-24">Mars</div></div>`,
  );
  expect(byId(root, "container").getBoundingClientRect().height).toBe(96);
});

test("the columns of a layout row share its width, offsets included, and stack on a narrow screen", async () => {
  const root = await render(`<div class="qti-layout-row qti-width-full">
    <div id="first" class="qti-layout-col3 qti-layout-offset3">Mars</div>
    <div id="second" class="qti-layout-col6">Venus</div>
  </div>`);
  await resizeViewport(1280, 720);
  const row = byId(root, "first").parentElement?.getBoundingClientRect();
  const first = byId(root, "first").getBoundingClientRect();
  const second = byId(root, "second").getBoundingClientRect();
  const width = row?.width ?? 0;
  // At 1200 CSS pixels and more, the document's fluid row of section 2.11.
  expect(first.width).toBeCloseTo((width * 23.076923076923077) / 100, 0);
  expect(first.left - (row?.left ?? 0)).toBeCloseTo(
    (width * 25.641025641025642) / 100,
    0,
  );
  expect(second.width).toBeCloseTo((width * 48.717948717948715) / 100, 0);
  expect(second.top).toBe(first.top);
  await page.viewport(DEFAULT_VIEWPORT.width, DEFAULT_VIEWPORT.height);
  const above = byId(root, "first").getBoundingClientRect();
  const stacked = byId(root, "second").getBoundingClientRect();
  expect(stacked.top).toBeGreaterThanOrEqual(above.bottom);
  expect(above.left).toBe(stacked.left);
});

/** player/rendering#Columns of the content at twice the size */
test("the columns of a layout row stack where the text is large for the room they have, whatever the screen", async () => {
  const root = await render(`<div class="qti-layout-row">
    <div id="first" class="qti-layout-col6">Mars</div>
    <div id="second" class="qti-layout-col6">Venus</div>
  </div>`);
  await resizeViewport(900, 720);
  const areStacked = () =>
    byId(root, "second").getBoundingClientRect().top >=
    byId(root, "first").getBoundingClientRect().bottom;
  expect(areStacked()).toBe(false);
  document.documentElement.style.fontSize = "200%";
  onTestFinished(() => {
    document.documentElement.style.fontSize = "";
  });
  expect(areStacked()).toBe(true);
  const { width } = byId(root, "first").getBoundingClientRect();
  expect(width).toBe(byId(root, "first").parentElement?.clientWidth);
});

test.each([
  [800, 42, 20],
  [1100, 60, 20],
  [1280, 70, 30],
])(
  "at %i CSS pixels, the first column of a row moves by its offset and has its width, of columns of %i and gutters of %i",
  async (viewport, column, gutter) => {
    const root = await render(
      `<div class="qti-layout-row qti-width-full"><div id="first" class="qti-layout-col3 qti-layout-offset3">Mars</div></div>`,
    );
    await resizeViewport(viewport, 720);
    const first = byId(root, "first");
    const row = first.parentElement?.getBoundingClientRect();
    const shown = first.getBoundingClientRect();
    const part = (row?.width ?? 0) / (12 * column + 11 * gutter);
    expect(shown.width).toBeCloseTo(part * (3 * column + 2 * gutter), 0);
    expect(shown.left - (row?.left ?? 0)).toBeCloseTo(
      part * 3 * (column + gutter),
      0,
    );
  },
);

test("a gap of a width class is as wide as its characters, and a narrow one as a target", async () => {
  const root = await render(
    `<qti-gap-match-interaction response-identifier="RESPONSE">
      <qti-gap-text identifier="W" match-max="1">winter</qti-gap-text>
      <p>Now is the <qti-gap identifier="G1" class="qti-input-width-20"/> of our <qti-gap identifier="G2" class="qti-input-width-1"/> discontent.</p>
    </qti-gap-match-interaction>`,
  );
  const gap = (identifier: string) =>
    root.querySelector<HTMLElement>(
      `.qti-gap[data-choice-identifier="${identifier}"]`,
    );
  const wide = gap("G1");
  const characters = document.createElement("span");
  characters.style.cssText = "display: inline-block; width: 20ch";
  wide?.after(characters);
  expect(wide?.getBoundingClientRect().width).toBeCloseTo(
    characters.getBoundingClientRect().width,
    1,
  );
  expect(gap("G2")?.getBoundingClientRect().width).toBe(44);
});

test("the shared CSS presents a stimulus, a rubric block, and the content of an interaction too", async () => {
  const root = await render(
    `<qti-choice-interaction response-identifier="RESPONSE"><qti-prompt><span id="prompt" class="qti-underline">Which</span> planet?</qti-prompt><qti-simple-choice identifier="A">Mars</qti-simple-choice></qti-choice-interaction>`,
    `<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="passage" title="Mars"><qti-stimulus-body><p id="stimulus" class="qti-padding-3 qti-well">Mars is red.</p></qti-stimulus-body></qti-assessment-stimulus>`,
    `<qti-rubric-block xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" view="candidate" use="instructions"><qti-content-body><p id="rubric" class="qti-align-center">Use a pencil.</p></qti-content-body></qti-rubric-block>`,
  );
  const renderer = root.host.getRootNode() as ShadowRoot;
  const shadowed = (selector: string, id: string) =>
    renderer.querySelector(selector)?.shadowRoot?.getElementById(id) ??
    document.body;
  expect(
    getComputedStyle(shadowed('[part="stimulus"]', "stimulus")).paddingTop,
  ).toBe("16px");
  expect(
    getComputedStyle(shadowed('[part="rubric-blocks"] > *', "rubric"))
      .textAlign,
  ).toBe("center");
  expect(getComputedStyle(byId(root, "prompt")).textDecorationLine).toBe(
    "underline",
  );
});

/**
 * Whether `element` of `host` is seen with a line beneath it: whether the
 * lowest row of pixels with any ink is dark from one side to the other.
 */
async function hasLineBeneath(host: HTMLElement, element: HTMLElement) {
  const picture = new Image();
  picture.src = `data:image/png;base64,${await page.screenshot({
    element: host,
    base64: true,
    save: false,
  })}`;
  await picture.decode();
  const canvas = new OffscreenCanvas(picture.width, picture.height);
  const context = canvas.getContext("2d");
  context?.drawImage(picture, 0, 0);
  const whole = host.getBoundingClientRect();
  const box = element.getBoundingClientRect();
  const scale = picture.width / whole.width;
  // The pixels at both sides are of the characters beside it too.
  const left = Math.ceil((box.left - whole.left) * scale) + 1;
  const width = Math.floor((box.right - whole.left) * scale) - 1 - left;
  const top = Math.round((box.top + box.height / 2 - whole.top) * scale);
  const height = Math.round(box.height * 0.75 * scale);
  const { data = [] } = context?.getImageData(left, top, width, height) ?? {};
  const lowest = Array.from({ length: height }, (_, row) =>
    Array.from(
      { length: width },
      (_, column) => (data[(row * width + column) * 4] ?? 255) < 128,
    ),
  ).findLast((row) => row.includes(true));
  return lowest?.every(Boolean) ?? false;
}

// player/rendering#Underlined comma
test("the underline of a bold comma and semicolon is seen from one side to the other", async () => {
  const underlined = [",", ";"].map(
    (text, at) => `<span id="U${at}" class="qti-underline">${text}</span>`,
  );
  const root = await render(
    `<p id="line">apel${underlined.join(" jeruk")} apel<span id="plain">,</span></p>`,
  );
  const { style } = byId(root, "line");
  style.fontWeight = "700";
  // In a small text the foot of a plain comma is as wide as the comma.
  style.fontSize = "48px";
  const { host } = root;
  if (!(host instanceof HTMLElement)) {
    throw new Error("the content stands in no element");
  }
  const seen = [];
  for (const id of ["U0", "U1", "plain"]) {
    seen.push(await hasLineBeneath(host, byId(root, id)));
  }
  expect(seen).toEqual([true, true, false]);
});
