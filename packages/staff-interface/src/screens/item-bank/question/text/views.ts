/**
 * How the text editor draws what candidates see otherwise than the page
 * would: a picture and what is kept, whose files lie where the document has
 * them, and what plays, which is heard and seen below the text.
 */
import type { Node } from "prosemirror-model";
import type {
  MarkViewConstructor,
  NodeView,
  NodeViewConstructor,
} from "prosemirror-view";

import { CONTENT_STYLES } from "@provatia/player-components/content-styles";

import type { Language } from "../../../../locales/locale.ts";
import type { TextEditorStrings } from "../../../../locales/part-strings.ts";
import { rootOf } from "../words.ts";

/** Where the page finds the file that a text names `source`. */
export type AddressOf = (source: string) => string | undefined;

/** The attribute that holds the name a drawn file has in its text. */
const SOURCE = "data-source";

/** Has each file drawn in `drawn` shown from where `addressOf` finds it. */
export function drawFiles(
  drawn: Element | ShadowRoot,
  addressOf: AddressOf,
): void {
  for (const { shadowRoot } of drawn.querySelectorAll(".staff-text-kept")) {
    if (shadowRoot !== null) {
      drawFiles(shadowRoot, addressOf);
    }
  }
  for (const each of drawn.querySelectorAll(`[${SOURCE}]`)) {
    const address = addressOf(each.getAttribute(SOURCE) ?? "");
    if (address === undefined) {
      each.removeAttribute("src");
    } else if (each.getAttribute("src") !== address) {
      each.setAttribute("src", address);
    }
  }
}

/** What a picture shows, as its alternative. */
function alternativeOf({ attrs }: Node): string {
  return (attrs["alt"] as string | null) ?? "";
}

/**
 * The view of a picture, which stays as what it shows is typed, so that the
 * browser does not fetch its file at each letter.
 */
function viewPicture(node: Node, addressOf: AddressOf): NodeView {
  const picture = document.createElement("img");
  const source = node.attrs["src"] as string;
  picture.setAttribute(SOURCE, source);
  picture.alt = alternativeOf(node);
  const holder = document.createElement("div");
  holder.append(picture);
  drawFiles(holder, addressOf);
  return {
    dom: picture,
    update: (changed) => {
      const isSame =
        changed.type === node.type && changed.attrs["src"] === source;
      if (isSame) {
        picture.alt = alternativeOf(changed);
      }
      return isSame;
    },
  };
}

/** What `markup` shows, whose files are found later. */
function drawMarkup(markup: string): readonly ChildNode[] {
  const drawn = document.importNode(rootOf(markup), true);
  for (const each of drawn.querySelectorAll("[src]")) {
    each.setAttribute(SOURCE, each.getAttribute("src") ?? "");
    each.removeAttribute("src");
  }
  // Its links lead candidates, and not whoever writes the text.
  for (const each of drawn.querySelectorAll("[href]")) {
    each.removeAttribute("href");
  }
  return [...drawn.childNodes];
}

/** The attribute of a drawn gap that holds its `id`. */
const GAP = "data-gap";

/** Has each gap drawn in `drawn` show the words that `wordsOf` gives it. */
export function drawGaps(
  drawn: Element,
  wordsOf: (id: string) => string,
  addressOf: AddressOf,
): void {
  for (const gap of drawn.querySelectorAll<HTMLElement>(`[${GAP}]`)) {
    const words = wordsOf(gap.getAttribute(GAP) ?? "");
    if (gap.dataset["words"] !== words) {
      gap.dataset["words"] = words;
      // An empty gap is as wide as a space, so that it is seen.
      gap.replaceChildren(...(words === "" ? ["\u2003"] : drawMarkup(words)));
      drawFiles(gap, addressOf);
    }
  }
}

/** The view of the gap `node`. */
function drawGap({ attrs }: Node): HTMLElement {
  const gap = document.createElement("span");
  gap.className = "staff-text-place";
  gap.setAttribute(GAP, attrs["id"] as string);
  return gap;
}

/** The styles that candidates see a text in. */
const SEEN = CONTENT_STYLES.flatMap((styles) =>
  styles instanceof CSSStyleSheet ? styles : (styles.styleSheet ?? []),
);

/** The name of a piece of a text, in `language`, which may be another's. */
function drawName(name: string, language: Language): HTMLElement {
  const label = document.createElement("small");
  label.lang = language;
  label.textContent = name;
  return label;
}

/**
 * What `node` keeps, as candidates see it, called `name`. Its styles are those
 * of the player, which end where it does.
 */
function drawKept(node: Node, name: HTMLElement): HTMLElement {
  const kept = document.createElement(node.isInline ? "span" : "div");
  kept.className = "staff-text-kept";
  const seen = kept.attachShadow({ mode: "open" });
  seen.adoptedStyleSheets = SEEN;
  seen.append(
    ...drawMarkup(node.attrs["markup"] as string),
    document.createElement("slot"),
  );
  kept.append(name);
  return kept;
}

/** The place of a sound or a video, called `name` as it is below the text. */
function drawMedia(name: HTMLElement): HTMLElement {
  const place = document.createElement("div");
  place.className = "staff-text-kept";
  place.append(name);
  return place;
}

/** How the words that a mark makes a place are drawn. */
const drawMark =
  (name: string): MarkViewConstructor =>
  () => {
    const dom = document.createElement("span");
    dom.className = name;
    return { dom, contentDOM: dom };
  };

/** The drawings of the words that are a place, by their mark. */
export const PLACED_WORDS: Readonly<Record<string, MarkViewConstructor>> = {
  word: drawMark("staff-text-place"),
  help: drawMark("staff-text-helped"),
};

/**
 * The drawings of a text editor, which calls what it draws by `words`, in
 * `language`, and whose files `addressOf` finds.
 */
export function viewsIn(
  words: TextEditorStrings,
  language: Language,
  addressOf: AddressOf,
  wordsOf: (id: string) => string,
): Record<string, NodeViewConstructor> {
  const drawing =
    (draw: (node: Node) => HTMLElement) =>
    (node: Node): NodeView => {
      const holder = document.createElement("div");
      const dom = draw(node);
      holder.append(dom);
      drawFiles(holder, addressOf);
      return { dom };
    };
  const kept = drawing((node) =>
    drawKept(node, drawName(words.kept, language)),
  );
  return {
    picture: (node) => viewPicture(node, addressOf),
    media: drawing(({ attrs }) => {
      const isVideo = (attrs["markup"] as string).startsWith("<video");
      return drawMedia(drawName(isVideo ? words.video : words.sound, language));
    }),
    kept_block: kept,
    kept_words: kept,
    gap: (node) => {
      const holder = document.createElement("div");
      const dom = drawGap(node);
      holder.append(dom);
      drawGaps(holder, wordsOf, addressOf);
      return { dom };
    },
  };
}
