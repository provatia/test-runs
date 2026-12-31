/** What is pasted into a text of a question, and what of it is left out. */
import {
  DOMParser as MarkupParser,
  type ParseOptions,
  type Schema,
  type Slice,
} from "prosemirror-model";

import { onlyPresenting } from "../formula/mathml.ts";
import { looksWithin, settleStyles } from "../looks.ts";
import { NAMED_BY, type PlaceKind } from "../words.ts";
import {
  HELD,
  LANGUAGES,
  LINE_SCHEMA,
  pictures,
  PLACES,
  WHOLES,
} from "./markup.ts";

/** What of a pasted text has no place in the text it is pasted into. */
export type LeftOut =
  "picture" | "table" | "media" | "kept" | "strike" | "color";

/** What a text knows of what was cut or copied from it. */
export interface Known {
  /** The kinds of place it has. */
  readonly kinds: () => readonly PlaceKind[];
  /**
   * Whether it has or had `whole`: a picture's file, or markup it keeps. A
   * video that it has is none, since a text shows it once.
   */
  readonly held: (whole: string) => boolean;
  /**
   * Whether it had the place `id` of `kind`, and has it no more, but for
   * help, which may stand for the same words twice.
   */
  readonly returns: (kind: PlaceKind, id: string) => boolean;
}

/** The elements that begin a line of their own in another program's text. */
const LINES = "p, div, li, tr, td, th, h1, h2, h3, h4, h5, h6";

/**
 * Whether `slice` brings words, a piece of a line, or cells. A picture that
 * is left out may leave its paragraph and the line breaks around it.
 */
export function bringsAnything({ content }: Slice): boolean {
  let is = false;
  content.descendants(({ isAtom, type }, _at, holder) => {
    is ||= isAtom
      ? type.name !== "hard_break"
      : holder?.type.name === "table_row";
  });
  return is;
}

/** Reads what is pasted, telling `onLeftOut` what of it is left out. */
export class PastedParser extends MarkupParser {
  readonly #onLeftOut: (leftOut: readonly LeftOut[]) => void;
  readonly #isLine: boolean;
  readonly #known: Known;

  constructor(
    schema: Schema,
    onLeftOut: (leftOut: readonly LeftOut[]) => void,
    known: Known,
  ) {
    // The paragraphs pasted into a line go into its own.
    super(
      schema,
      MarkupParser.fromSchema(schema).rules.filter(
        ({ tag }) => schema !== LINE_SCHEMA || tag !== "p",
      ),
    );
    this.#onLeftOut = onLeftOut;
    this.#known = known;
    this.#isLine = schema === LINE_SCHEMA;
  }

  override parseSlice(pasted: HTMLElement, options?: ParseOptions): Slice {
    const leftOut: LeftOut[] = [];
    for (const formula of pasted.querySelectorAll("math")) {
      onlyPresenting(formula);
    }
    // ProseMirror marks what it copies, which alone may name a place.
    const isOwn = pasted.querySelector("[data-pm-slice]") !== null;
    const isHeld = (element: Element, name: string) =>
      isOwn && this.#known.held(element.getAttribute(name) ?? "");
    if (
      [...pasted.querySelectorAll("img, svg, picture")].some(
        (picture) =>
          picture.closest(`[${HELD.node}]`) === null && !isHeld(picture, "src"),
      )
    ) {
      leftOut.push("picture");
    }
    const strange = [...pasted.querySelectorAll(`[${HELD.node}]`)].filter(
      (whole) => !isHeld(whole, HELD.markup),
    );
    const isMedia = (whole: Element) =>
      whole.getAttribute(HELD.node) === "media";
    if (strange.some(isMedia)) {
      leftOut.push("media");
    }
    if (!strange.every(isMedia)) {
      leftOut.push("kept");
    }
    if (!isOwn) {
      settleStyles(pasted);
      const lost = looksWithin(pasted);
      leftOut.push(
        ...(["strike", "color"] as const).filter((look) => lost.includes(look)),
      );
    }
    if (this.#isLine) {
      if (pasted.querySelector("table") !== null) {
        leftOut.push("table");
      }
      // Words that stood on two lines stay two words on one.
      for (const each of pasted.querySelectorAll("br")) {
        each.replaceWith(" ");
      }
      for (const each of pasted.querySelectorAll(LINES)) {
        if (each.nextElementSibling !== null) {
          each.append(" ");
        }
      }
    }
    this.#onLeftOut(leftOut);
    return isOwn
      ? this.#own(pasted).parseSlice(pasted, options)
      : super.parseSlice(pasted, options);
  }

  /**
   * Reads `pasted`, which was cut or copied from a text of this editor. A
   * place that returns to this text is there again; every other one is its
   * words, since what was asked about it stays where it was. A file
   * and what is kept are put in where this text has or had them: those of
   * another question lie elsewhere, and a copy may be forged.
   */
  #own(pasted: HTMLElement): MarkupParser {
    const { held, kinds: kindsOf, returns } = this.#known;
    const kinds = kindsOf();
    const named = Object.values(NAMED_BY).map((name) => `span[${name}]`);
    for (const span of pasted.querySelectorAll(named.join())) {
      const kind = kinds.find((each) =>
        returns(each, span.getAttribute(NAMED_BY[each]) ?? ""),
      );
      if (kind === undefined) {
        span.replaceWith(...span.childNodes);
      } else if (kind === "gap") {
        span.replaceChildren();
      }
    }
    return new MarkupParser(this.schema, [
      ...kinds.map((kind) => PLACES[kind]),
      ...WHOLES.filter((node) => this.schema.nodes[node] !== undefined).map(
        (node) => ({
          tag: `[${HELD.node}="${node}"]`,
          node,
          getAttrs: (element: Element) => {
            const markup = element.getAttribute(HELD.markup) ?? "";
            return held(markup) && { markup };
          },
        }),
      ),
      pictures(held),
      ...LANGUAGES.filter(({ tag }) => !this.#isLine || tag !== "p"),
      ...this.rules,
    ]);
  }
}
