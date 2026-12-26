/** What a text of a question says and shows, read from its markup. */
import {
  formulaOnOneLine,
  scriptOnOneLine,
} from "@provatia/player-components/formula-on-one-line";

/** The namespace of the markup, which the API's texts do not state. */
export const XHTML = "http://www.w3.org/1999/xhtml";

/** What says something without a word. */
const SHOWING = "math, img, audio, video, object";

/** The elements that stand in a line. */
export const IN_LINES =
  "span, a, abbr, bdi, bdo, br, cite, code, dfn, em, i, b, kbd, label, q, ruby, samp, small, strong, sub, sup, var, img, math, qti-printed-variable";

/** The element that holds `markup`. */
export function rootOf(markup: string): Element {
  return new DOMParser().parseFromString(
    `<div xmlns="${XHTML}">${markup}</div>`,
    "application/xhtml+xml",
  ).documentElement;
}

/**
 * What `node`, which follows the character `before`, says, with `ofPicture`
 * for each picture in it.
 */
function saidBy(
  node: Node,
  ofPicture: (picture: Element) => string,
  before = "",
): string {
  if (!(node instanceof Element)) {
    return node instanceof Text ? node.data : "";
  }
  switch (node.localName) {
    // How the words beside it are read.
    case "rt":
    case "rp":
      return "";
    case "br":
      return " ";
    case "img":
      return ofPicture(node);
    case "math":
      return formulaOnOneLine(node);
  }
  let said = "";
  let last = before;
  for (const child of node.childNodes) {
    const next = saidBy(child, ofPicture, last);
    said += next;
    last = next.at(-1) ?? last;
  }
  if (node.localName === "sup" || node.localName === "sub") {
    return scriptOnOneLine(node.localName, said, before);
  }
  return node.matches(IN_LINES) ? said : `${said} `;
}

/** `said` with one space wherever it has some. */
function spaced(said: string): string {
  return said.replaceAll(/\s+/g, " ").trim();
}

/** The words of `markup`, on one line, as the platform makes a title of them. */
export function wordsOf(markup: string): string {
  return spaced(saidBy(rootOf(markup), () => ""));
}

/** What names `root` in a list or a button: its words, and what it shows. */
function nameIn(root: Element): string {
  return spaced(
    saidBy(root, (picture) => ` ${picture.getAttribute("alt") ?? ""} `),
  );
}

/** What names `markup` in a list or a button: its words, and what it shows. */
export function nameOf(markup: string): string {
  return nameIn(rootOf(markup));
}

/**
 * `text` without the control characters that XML has none of, and with a mark
 * for each half of a character, which the browser reads no XML with: a PDF
 * gives either.
 */
export function wholeText(text: string): string {
  return text.toWellFormed().replaceAll(/[^\P{Cc}\t\n]/gu, "");
}

/** The markup that `root` holds. */
export function markupIn(root: Element): string {
  return wholeText(new XMLSerializer().serializeToString(root))
    .replace(/^<div[^>]*?(\/>|>)/, "")
    .replace(/<\/div>$/, "");
}

/** The markup that says `words`. */
export function markupOf(words: string): string {
  const root = rootOf("");
  root.textContent = words;
  return markupIn(root);
}

/** Whether a text of the markup `markup` shows nothing. */
export function isBlank(markup: string): boolean {
  if (markup.trim() === "") {
    return true;
  }
  const root = rootOf(markup);
  return root.textContent.trim() === "" && root.querySelector(SHOWING) === null;
}

/** Whether `title` is the first words of `markup`, as a title made of it is. */
export function saysAsTitle(markup: string, title: string): boolean {
  const lettersOf = (words: string) => words.replaceAll(/\s/g, "");
  return lettersOf(wordsOf(markup)).startsWith(lettersOf(title));
}

/** Whether a picture of `markup` neither says what it shows nor decorates. */
export function hasUndescribed(markup: string): boolean {
  return (
    markup.includes("<img") &&
    rootOf(markup).querySelector("img:not([alt])") !== null
  );
}

/** Whether `markup` holds a formula that cannot be read, as it was written. */
export function hasUnreadFormula(markup: string): boolean {
  return markup.includes("<merror");
}

/** The files that the elements `element` of `markup` play, in its order. */
export function playedIn(
  markup: string,
  element: "audio" | "video",
): readonly string[] {
  return markup.includes(`<${element}`)
    ? [...rootOf(markup).querySelectorAll(element)].map(
        (each) => each.getAttribute("src") ?? "",
      )
    : [];
}

/** {@link playedIn}, each once. */
export function filesIn(
  markup: string,
  element: "audio" | "video",
): readonly string[] {
  return [...new Set(playedIn(markup, element))];
}

/** Whether `markup` plays a file after the first gap or word that it marks. */
export function playsAfterPlace(markup: string): boolean {
  const all = [...rootOf(markup).querySelectorAll("span[id], audio, video")];
  const first = all.findIndex(({ localName }) => localName === "span");
  return (
    first !== -1 &&
    all.findLastIndex(({ localName }) => localName !== "span") > first
  );
}

/**
 * What a place in a text is: a gap in the place of its words, words that are
 * marked for the question, or words that have help.
 */
export type PlaceKind = "gap" | "word" | "help";

/** The attribute by which the markup names each kind of place. */
export const NAMED_BY: Readonly<Record<PlaceKind, string>> = {
  gap: "id",
  word: "id",
  help: "data-catalog-idref",
};

/** A place that a text marks. */
export interface MarkedPlace {
  /** What the question names it by. */
  readonly id: string;
  /** What names the words that are marked, empty for a gap. */
  readonly words: string;
}

/** The elements of `root` that mark a place of `kind`. */
function markedIn(root: Element, kind: PlaceKind): readonly Element[] {
  return [...root.querySelectorAll(`span[${NAMED_BY[kind]}]`)].filter(
    (span) => span.hasChildNodes() === (kind !== "gap"),
  );
}

/**
 * The places of `kind` that `markup` marks, in its order. The same help may
 * stand for words in several, of which the first names it.
 */
export function markedPlacesOf(
  markup: string,
  kind: PlaceKind,
): readonly MarkedPlace[] {
  const places = markup.includes("<span")
    ? markedIn(rootOf(markup), kind).map((span) => ({
        id: span.getAttribute(NAMED_BY[kind]) ?? "",
        words: nameIn(span),
      }))
    : [];
  return kind === "help"
    ? places.filter(
        ({ id }, index) =>
          places.findIndex((other) => other.id === id) === index,
      )
    : places;
}

/**
 * `markup` with words in the place of each of its places of `kind`: those it
 * marks, or those that `wordsIn` gives a gap, as markup.
 */
export function withoutPlaces(
  markup: string,
  kind: "gap" | "word",
  wordsIn: (id: string) => string,
): string {
  const root = rootOf(markup);
  for (const span of markedIn(root, kind)) {
    span.replaceWith(
      ...(kind === "gap" ? rootOf(wordsIn(span.id)) : span).childNodes,
    );
  }
  return markupIn(root);
}
