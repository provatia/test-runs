/**
 * The size at which the pictures of the content are drawn, in items placed in a
 * page as wide as a phone or a computer.
 */
import { allThroughShadowRoots } from "@provatia/browser-testing/shadow-roots";
import { expect, onTestFinished, test } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import { type ActiveSupports, NO_SUPPORTS } from "../../../src/index.ts";
import { bodyRoot, placeItem } from "../../placed-item.ts";
import { turnedOn } from "../../supports.ts";
import { resizeViewport } from "../../viewport.ts";

/** The URL of a drawing of 300 by 200, of `size` where it states one. */
function drawing(size = ""): string {
  return `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" ${size} viewBox="0 0 300 200"/>`)}`;
}

/** Has `picture` show `url`, and waits until it does. */
async function show(picture: HTMLImageElement, url: string): Promise<void> {
  await new Promise((resolve) => {
    picture.addEventListener("load", resolve, { once: true });
    picture.src = url;
  });
}

/**
 * An item with `body`, and its pictures, each once it has loaded `url`, which
 * no content may name.
 */
async function placePictures(
  body: string,
  url: string,
  supports: ActiveSupports = NO_SUPPORTS,
) {
  // As the player leaves it beside a question.
  document.body.style.paddingInline =
    "var(--provatia-semantic-space-inset-region)";
  onTestFinished(() => {
    document.body.style.paddingInline = "";
  });
  const item = placeItem(
    itemMarkup(
      body,
      '<qti-response-declaration identifier="RESPONSE" cardinality="ordered" base-type="identifier"/>',
    ),
  );
  item.supports = supports;
  await item.updateComplete;
  const pictures = [...bodyRoot(item).querySelectorAll("img")];
  await Promise.all(pictures.map((picture) => show(picture, url)));
  return {
    item,
    pictures,
    /** The boxes of the pictures, from the top, and from the left. */
    boxes: () => pictures.map((picture) => picture.getBoundingClientRect()),
  };
}

const SIZED = drawing('width="300" height="200"');

/** Words that fill a phone, beside which a picture has little room. */
const WORDS = "Blood enters the right half of the heart. ".repeat(6);

/** An order of three choices that hold a picture each, of the class `name`. */
function order(name: string): string {
  const choices = ["A", "B", "C"].map(
    (identifier) =>
      `<qti-simple-choice identifier="${identifier}"><img src="/heart.svg" alt="Heart ${identifier}"/></qti-simple-choice>`,
  );
  return `<qti-order-interaction class="${name}" response-identifier="RESPONSE">${choices.join("")}</qti-order-interaction>`;
}

const PICTURE = '<img src="/heart.svg" alt="A heart"/>';

const SENTENCE = "Blood enters the right half of the heart.";

/** A table of one row, whose cells hold `contents`. */
function row(...contents: readonly string[]): string {
  return `<table><tbody><tr>${contents.map((content) => `<td>${content}</td>`).join("")}</tr></tbody></table>`;
}

/**
 * How far words, or another picture, lie over each of `pictures`, in CSS pixels
 * across.
 */
function covered(pictures: readonly HTMLImageElement[]): readonly number[] {
  const words = allThroughShadowRoots(document, "*")
    .map(({ shadowRoot }) => shadowRoot)
    .filter((root) => root !== null)
    .flatMap((root) => {
      const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
      const rects: DOMRect[] = [];
      while (walker.nextNode() !== null) {
        const range = document.createRange();
        range.selectNodeContents(walker.currentNode);
        rects.push(...range.getClientRects());
      }
      return rects;
    });
  return pictures.map((picture) => {
    const box = picture.getBoundingClientRect();
    const others = pictures
      .filter((other) => other !== picture)
      .map((other) => other.getBoundingClientRect());
    return Math.max(
      0,
      ...[...words, ...others]
        .filter(
          ({ top, bottom }) =>
            Math.min(bottom, box.bottom) - Math.max(top, box.top) > 1,
        )
        .map(
          ({ left, right }) =>
            Math.min(right, box.right) - Math.max(left, box.left),
        ),
    );
  });
}

/** player/rendering#Diagram beside words in a table */
/** player/rendering#Row of pictures wider than a phone */
/** player/rendering#Picture in a box of the content's own in a cell */
test.each<[string, string, number?]>([
  ["a picture beside a sentence in a table", row(PICTURE, SENTENCE), 140],
  ["a picture beside six sentences in a table", row(PICTURE, WORDS), 140],
  [
    "a picture in a table that only places what it holds",
    row(PICTURE, WORDS).replace("<table>", '<table role="presentation">'),
    140,
  ],
  ["two pictures beside words in a table", row(PICTURE, PICTURE, WORDS), 140],
  [
    "five pictures in a row of a table",
    row(...Array<string>(5).fill(PICTURE)),
    140,
  ],
  [
    "a picture in a cell of which the width and the height are stated",
    row(
      '<img src="/heart.svg" alt="A heart" width="300" height="200"/>',
      WORDS,
    ),
    140,
  ],
  [
    "a picture in a cell of which the height is stated",
    row('<img src="/heart.svg" alt="A heart" height="160"/>', WORDS),
    140,
  ],
  [
    "a picture stated to be as wide as its cell",
    row('<img src="/heart.svg" alt="A heart" width="100%"/>', WORDS),
    140,
  ],
  [
    "a picture stated to be 60 wide in a cell",
    row('<img src="/heart.svg" alt="A heart" width="60"/>', WORDS),
    60,
  ],
  [
    "a picture of a class of a width in a cell",
    row('<img class="qti-width-20" src="/heart.svg" alt="A heart"/>', WORDS),
    80,
  ],
  [
    "a picture in a box of a given width in a cell",
    row(`<div class="qti-width-20">${PICTURE}</div>`, WORDS),
  ],
  [
    "a picture in a box at the side of a cell",
    row(
      `<div class="qti-float-left qti-width-20">${PICTURE}</div><p>${WORDS}</p>`,
    ),
  ],
  [
    "a picture in a box beside another in a cell",
    row(
      `<div class="qti-display-flex"><div>${PICTURE}</div><div>${WORDS}</div></div>`,
    ),
  ],
  [
    "a picture in a column within a cell",
    row(
      `<div class="qti-layout-row"><div class="qti-layout-col4">${PICTURE}</div><div class="qti-layout-col8">${WORDS}</div></div>`,
    ),
  ],
  [
    "a picture in a choice in a cell",
    row(
      `<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-simple-choice identifier="A">${PICTURE}</qti-simple-choice><qti-simple-choice identifier="B">${PICTURE} ${SENTENCE}</qti-simple-choice></qti-choice-interaction>`,
      WORDS,
    ),
  ],
  ["the pictures of an order", order(""), 140],
  [
    "the pictures of an order side by side",
    order("qti-orientation-horizontal"),
    140,
  ],
  [
    "the pictures of an order beside its choices",
    order("qti-choices-left"),
    140,
  ],
])(
  "nothing lies over %s, on a phone and on a computer, nor with the text at twice its size",
  async (_, body, least = 1) => {
    const root = document.documentElement;
    onTestFinished(() => {
      root.style.fontSize = "";
    });
    const { pictures, boxes } = await placePictures(body, SIZED);
    for (const size of ["100%", "200%"]) {
      root.style.fontSize = size;
      for (const width of [1280, 768, 390, 320]) {
        await resizeViewport(width, 844);
        const seen = () => ({
          at: [size, width],
          covered: covered(pictures).filter((pixels) => pixels > 1),
          narrow: boxes()
            .map((box) => Math.round(box.width))
            .filter((across) => across < least),
          distorted: boxes().filter(
            (box) =>
              getComputedStyle(pictures[0] as Element).objectFit === "fill" &&
              Math.abs(box.width / box.height - 1.5) > 0.1,
          ),
          isPageWider: root.scrollWidth > width,
        });
        await expect.poll(seen).toEqual({
          at: [size, width],
          covered: [],
          narrow: [],
          distorted: [],
          isPageWider: false,
        });
      }
    }
  },
);

/** player/rendering#Two pictures beside each other on a phone */
test("two pictures beside each other in a table have room on a phone, and a small one keeps its size", async () => {
  await resizeViewport(360, 740);
  const { item, pictures, boxes } = await placePictures(
    row(PICTURE, PICTURE),
    SIZED,
  );
  const [first = new DOMRect(), second = new DOMRect()] = boxes();
  expect(first.width).toBeGreaterThanOrEqual(140);
  expect(first.right).toBeLessThan(second.left);
  expect(second.right).toBeLessThan(item.getBoundingClientRect().right);
  await Promise.all(
    pictures.map((picture) => show(picture, drawing('width="30" height="20"'))),
  );
  expect(boxes().map(({ width }) => width)).toEqual([30, 30]);
});

/** player/rendering#Row of small pictures */
test("ten small pictures in a row make their table no wider than they are", async () => {
  await resizeViewport(1280, 844);
  const { pictures, boxes } = await placePictures(
    row(...Array<string>(10).fill(PICTURE)),
    drawing('width="30" height="20"'),
  );
  await resizeViewport(390, 844);
  const [region] = allThroughShadowRoots(document, "#region");
  await expect.poll(() => region?.scrollWidth ?? 0).toBeGreaterThan(390);
  // The least of a cell is the size of a target.
  expect(region?.scrollWidth).toBeLessThan(10 * 70);
  expect(boxes().map(({ width }) => width)).toEqual(pictures.map(() => 30));
});

/** player/rendering#Least width of a cell in a stylesheet */
test("the least width that a stylesheet gives the cells of a table stays", async () => {
  await resizeViewport(1280, 844);
  const { item, boxes } = await placePictures(row(PICTURE, WORDS), SIZED);
  const own = document.createElement("style");
  own.textContent = "td { min-width: 200px; }";
  bodyRoot(item).prepend(own);
  await resizeViewport(390, 844);
  await expect.poll(() => Math.round(boxes()[0]?.width ?? 0)).toBe(200);
});

/** player/rendering#Pictures magnified on a phone */
test.each([
  ["a table", row(PICTURE, WORDS)],
  ["an order", order("")],
  ["an order side by side", order("qti-orientation-horizontal")],
])(
  "magnified to twice its size on a narrow phone, %s keeps its pictures readable and within the question",
  async (_, body) => {
    await resizeViewport(320, 696);
    const { item, pictures, boxes } = await placePictures(
      body,
      SIZED,
      turnedOn(
        ["magnification"],
        '<magnification><all-content zoom-amount="2"/></magnification>',
      ),
    );
    await expect
      .poll(() => Math.min(...boxes().map(({ width }) => Math.round(width))))
      .toBeGreaterThanOrEqual(140);
    expect(Math.max(...boxes().map(({ right }) => right))).toBeLessThan(
      item.getBoundingClientRect().right,
    );
    expect(covered(pictures).filter((pixels) => pixels > 1)).toEqual([]);
  },
);

/** player/rendering#Small drawing of which the height alone is stated */
test.each([
  ["a drawing without a size of its own", drawing(), 60],
  ["a picture", SIZED, 60],
  [
    "a picture wider than its column",
    drawing('width="30000" height="200"'),
    undefined,
  ],
])(
  "%s of which the content states the height alone is that high, in its proportions",
  async (_, url, width) => {
    const { item, boxes } = await placePictures(
      '<p>The sign <img src="/sign.svg" alt="a triangle" height="40"/> warns.</p>',
      url,
    );
    const [box = new DOMRect()] = boxes();
    expect(box.height).toBe(40);
    if (width === undefined) {
      expect(box.width).toBeLessThanOrEqual(item.clientWidth);
    } else {
      expect(box.width).toBeCloseTo(width, 0);
    }
  },
);

/** player/rendering#Pictures put in order on a phone */
test.each(["", "qti-orientation-horizontal"])(
  "on a phone, the pictures of an order of the class '%s' stand one under another, and stay readable",
  async (name) => {
    await resizeViewport(390, 844);
    const { item, boxes } = await placePictures(order(name), SIZED);
    await expect
      .poll(() => new Set(boxes().map(({ left }) => left)).size)
      .toBe(1);
    for (const { width, right } of boxes()) {
      expect(width).toBeGreaterThanOrEqual(140);
      expect(right).toBeLessThan(item.getBoundingClientRect().right);
    }
  },
);

/** player/rendering#Pictures put in order side by side */
test("with room, the pictures of a horizontal order stand side by side", async () => {
  await resizeViewport(1280, 844);
  const { boxes } = await placePictures(
    order("qti-orientation-horizontal"),
    SIZED,
  );
  expect(new Set(boxes().map(({ top }) => top)).size).toBe(1);
  expect(boxes()[0]?.width).toBeGreaterThanOrEqual(140);
});

/** player/rendering#Pictures as the headings of a table of statements */
test.each([
  [1280, 1],
  [390, 2],
])(
  "%i pixels wide, pictures above the cells of a table of statements stand in %i lines at most, and stay readable",
  async (width, lines) => {
    await resizeViewport(width, 844);
    const set = (choices: readonly string[]) =>
      `<qti-simple-match-set>${choices
        .map(
          (content, index) =>
            `<qti-simple-associable-choice identifier="C${String(index)}" match-max="1">${content}</qti-simple-associable-choice>`,
        )
        .join("")}</qti-simple-match-set>`;
    const { item, boxes } = await placePictures(
      `<qti-match-interaction class="qti-match-tabular" response-identifier="RESPONSE">${set([WORDS])}${set([PICTURE, PICTURE])}</qti-match-interaction>`,
      SIZED,
    );
    await expect
      .poll(() => new Set(boxes().map(({ top }) => top)).size)
      .toBe(lines);
    for (const box of boxes()) {
      expect(box.width).toBeGreaterThanOrEqual(140);
      expect(box.right).toBeLessThan(item.getBoundingClientRect().right);
    }
  },
);
