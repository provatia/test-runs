/**
 * How the words of a pasted HTML look, whichever program wrote it: one says
 * that a word is bold by an element, another by a style, and a spreadsheet by
 * a class of the style sheet that it copies too.
 */

/** A look that words may have beside those around them. */
export type Look = "strong" | "em" | "underline" | "strike" | "color";

export type Looks = Readonly<Record<Look, boolean>>;

export const PLAIN: Looks = {
  strong: false,
  em: false,
  underline: false,
  strike: false,
  color: false,
};

/** The styles by which words look otherwise, or are signs of a font. */
const STYLES = [
  "font-family",
  "font-weight",
  "font-style",
  "text-decoration-line",
  "color",
  "background-color",
];

/** The CSS weight from which words are bold. */
const BOLD_FROM = 600;

/** How far apart the red, green, and blue of a colour are that is no grey. */
const COLORED_FROM = 60;

/** What red, green, or blue a background has less of that is not white. */
const WHITE_FROM = 240;

/** The elements that stand on lines of their own. */
const LINES =
  "address, blockquote, caption, dd, div, dl, dt, h1, h2, h3, h4, h5, h6, li, ol, p, pre, td, th, ul";

/**
 * Gives each element of `root` the styles that its style sheets have for it,
 * and the words of a link the look of those around it: the program draws the
 * link so, and not the author.
 */
export function settleStyles(root: Element): void {
  const rules = [...root.querySelectorAll("style")].flatMap(
    ({ textContent }) => {
      const sheet = new CSSStyleSheet();
      sheet.replaceSync(textContent);
      return [...sheet.cssRules].filter((rule) => rule instanceof CSSStyleRule);
    },
  );
  // Of two rules the last holds, and what the element states itself over both.
  for (const { style, selectorText } of rules.toReversed()) {
    const said = STYLES.flatMap((name) => {
      const value = style.getPropertyValue(name);
      return value === "" ? [] : [`${name}:${value};`];
    }).join("");
    if (said !== "") {
      for (const each of root.querySelectorAll(selectorText)) {
        each.setAttribute("style", said + (each.getAttribute("style") ?? ""));
      }
    }
  }
  for (const each of root.querySelectorAll("a[href], a[href] *")) {
    if (each instanceof HTMLElement) {
      each.style.removeProperty("color");
      each.style.removeProperty("text-decoration");
    }
    if (each.localName === "u") {
      each.replaceWith(...each.childNodes);
    }
  }
}

/** What reads a colour, however it is written. */
let ink: CanvasRenderingContext2D | null | undefined;

/** The red, green, and blue of `color`, unless one sees through it. */
function lightOf(color: string): readonly number[] | undefined {
  ink ??= document.createElement("canvas").getContext("2d");
  if (!ink) {
    return undefined;
  }
  ink.fillStyle = "#000";
  ink.fillStyle = color;
  const hex = /^#(..)(..)(..)$/.exec(ink.fillStyle)?.slice(1);
  if (hex !== undefined) {
    return hex.map((digits) => parseInt(digits, 16));
  }
  const [red = 0, green = 0, blue = 0, alpha = 0] = Array.from(
    ink.fillStyle.matchAll(/[\d.]+/g),
    ([number]) => Number(number),
  );
  return alpha === 0 ? undefined : [red, green, blue];
}

/** Whether words of `color` are in a colour, and not in black or a grey. */
function isColored(color: string): boolean {
  const light = lightOf(color) ?? [0];
  return Math.max(...light) - Math.min(...light) >= COLORED_FROM;
}

/** Whether `background` marks the words before it. */
function isHighlight(background: string): boolean {
  return Math.min(...(lightOf(background) ?? [WHITE_FROM])) < WHITE_FROM;
}

/** What `stated` says, once `isSo` reads it, or else `otherwise`. */
function sayOf(
  stated: string | null | undefined,
  isSo: (stated: string) => boolean,
  otherwise: boolean,
): boolean {
  return stated ? isSo(stated) : otherwise;
}

/** How the words of `element` look, among words that look like `around`. */
export function looksOf(element: Element, around: Looks): Looks {
  const { localName } = element;
  if (!(element instanceof HTMLElement)) {
    return around;
  }
  const { fontWeight, fontStyle, textDecorationLine, color, backgroundColor } =
    element.style;
  /** Whether a line is there, which only "none" takes from words within. */
  const isDrawn = (line: string, before: boolean) =>
    sayOf(
      textDecorationLine,
      (stated) => stated.includes(line) || (before && stated !== "none"),
      before,
    );
  return {
    strong: sayOf(
      fontWeight,
      (weight) => weight.startsWith("bold") || Number(weight) >= BOLD_FROM,
      around.strong || localName === "b" || localName === "strong",
    ),
    em: sayOf(
      fontStyle,
      (style) => style !== "normal",
      around.em || localName === "i" || localName === "em",
    ),
    underline: isDrawn("underline", around.underline || localName === "u"),
    strike: isDrawn(
      "line-through",
      around.strike || localName === "s" || localName === "strike",
    ),
    color:
      sayOf(
        color || (localName === "font" ? element.getAttribute("color") : ""),
        isColored,
        around.color,
      ) ||
      localName === "mark" ||
      sayOf(backgroundColor, isHighlight, false),
  };
}

/** The looks that a part of a line of `root` has, and the rest of it has not. */
export function looksWithin(root: Element): readonly Look[] {
  const lines = new Map<Element | undefined, Looks[]>();
  const read = (element: Element, looks: Looks) => {
    for (const child of element.childNodes) {
      if (child instanceof Element && child.localName !== "style") {
        read(child, looksOf(child, looks));
      } else if (child instanceof Text && /\S/.test(child.data)) {
        const line = element.closest(LINES) ?? undefined;
        lines.set(line, [...(lines.get(line) ?? []), looks]);
      }
    }
  };
  read(root, PLAIN);
  return (Object.keys(PLAIN) as Look[]).filter((look) =>
    [...lines.values()].some(
      (words) =>
        words.some((each) => each[look]) && !words.every((each) => each[look]),
    ),
  );
}
