/** What a text of a question says and shows, read from its markup. */

/** The namespace of the markup, which the API's texts do not state. */
export const XHTML = "http://www.w3.org/1999/xhtml";

/** What says something without a word. */
const SHOWING = "math, img, audio, video, object";

/** The element that holds `markup`. */
export function rootOf(markup: string): Element {
  return new DOMParser().parseFromString(
    `<div xmlns="${XHTML}">${markup}</div>`,
    "application/xhtml+xml",
  ).documentElement;
}

/** The words of `markup`, to name it by. */
export function wordsOf(markup: string): string {
  return rootOf(markup).textContent.trim();
}

/**
 * The markup that `root` holds, without the control characters XML has none
 * of.
 */
export function markupIn(root: Element): string {
  return new XMLSerializer()
    .serializeToString(root)
    .replaceAll(/[^\P{Cc}\t\n]/gu, "")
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

/** The letters of `markup`, but those that say how others are read. */
function lettersOf(markup: string): string {
  const root = rootOf(markup);
  for (const reading of root.querySelectorAll("rt, rp")) {
    reading.remove();
  }
  return root.textContent.replaceAll(/\s/g, "");
}

/** Whether `title` is the first words of `markup`, as a title made of it is. */
export function saysAsTitle(markup: string, title: string): boolean {
  return lettersOf(markup).startsWith(title.replaceAll(/\s/g, ""));
}

/** Whether a picture of `markup` neither says what it shows nor decorates. */
export function hasUndescribed(markup: string): boolean {
  return (
    markup.includes("<img") &&
    rootOf(markup).querySelector("img:not([alt])") !== null
  );
}

/** The files that the elements `element` of `markup` show, each once. */
export function filesIn(
  markup: string,
  element: "audio" | "video",
): readonly string[] {
  if (!markup.includes(`<${element}`)) {
    return [];
  }
  return [
    ...new Set(
      [...rootOf(markup).querySelectorAll(element)].map(
        (each) => each.getAttribute("src") ?? "",
      ),
    ),
  ];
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
  /** The words that are marked, none for a gap. */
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
export function placesOf(
  markup: string,
  kind: PlaceKind,
): readonly MarkedPlace[] {
  const places = markup.includes("<span")
    ? markedIn(rootOf(markup), kind).map((span) => ({
        id: span.getAttribute(NAMED_BY[kind]) ?? "",
        words: span.textContent.trim(),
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
