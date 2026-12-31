/**
 * The looks of words in a pasted text, where a mark stands before them and one
 * behind them: `the word [u]rapid[/u]`. A look is read apart from the words,
 * and stays with each character.
 */
import type { ScriptKind } from "@provatia/player-components/formula-on-one-line";

import type { Look } from "../looks.ts";
import { behindHead } from "./clipboard/heads.ts";

/** A look that words of a pasted text may have. */
export type Marked = Look | ScriptKind;

/**
 * The looks, the outermost first where words have two, each with the names of
 * its marks. Those of a look that no question can have are words of the
 * interface, in each of its languages.
 */
const NAMES: Readonly<Record<Marked, readonly string[]>> = {
  strong: ["b"],
  em: ["i"],
  underline: ["u"],
  sup: ["sup"],
  sub: ["sub"],
  strike: ["strike", "coret"],
  color: ["colour", "warna"],
};

export const LOOKS = Object.keys(NAMES) as readonly Marked[];

/** What stands before words of each look, and behind them. */
type Around = Readonly<
  Partial<Record<Marked, readonly [before: string, behind: string]>>
>;

/** The markup of each look that a text of a question can have. */
export const MARKUP: Around = {
  strong: ["<strong>", "</strong>"],
  em: ["<em>", "</em>"],
  underline: ['<span class="qti-underline">', "</span>"],
  sup: ["<sup>", "</sup>"],
  sub: ["<sub>", "</sub>"],
};

/** What `of` gives for each look, by its place among them. */
function eachLook(
  of: (look: Marked, index: number) => readonly [string, string],
): Around {
  return Object.fromEntries(
    LOOKS.map((look, index) => [look, of(look, index)]),
  );
}

/**
 * The marks of each look, in which `strike` and `color` name those that no
 * question can have.
 */
export function marksOf(lost: Readonly<Record<"strike" | "color", string>>) {
  return eachLook((look) => {
    const name =
      look === "strike" || look === "color" ? lost[look] : NAMES[look][0];
    return [`[${name ?? ""}]`, `[/${name ?? ""}]`];
  });
}

/** The first of the characters that stand for marks while an HTML is read. */
const FIRST_SIGN = 0xfdd1;

/** Two characters for each look, which no text has. */
const SIGNS = eachLook((_look, index) => [
  String.fromCharCode(FIRST_SIGN + 2 * index),
  String.fromCharCode(FIRST_SIGN + 2 * index + 1),
]);

/** Each of them. */
const SIGN = /[\uFDD1-\uFDDE]/g;

/** What stands for a picture, a formula, or a table while an HTML is read. */
const LOSS = /\uFFFC\d+\uFFFC/g;

/** A line, or a cell, of a text, or what an element of an HTML begins. */
const LINE = /[^\n\t\uFDD0]+/g;

/** What says something, and does not only part words or close them. */
const SAYING = /[^\s\p{P}]/u;

/** A text without marks, and the looks of each of its characters. */
export interface MarkedText {
  readonly text: string;
  /** For each character the sum of the {@link bitOf} of its looks. */
  readonly looks: readonly number[];
}

/** What stands for `look` among the looks of a character. */
export function bitOf(look: Marked): number {
  return 1 << LOOKS.indexOf(look);
}

/** `text`, whose looks stand between what `around` has for them. */
export function written({ text, looks }: MarkedText, around: Around): string {
  let whole = "";
  let from = 0;
  let open: readonly Marked[] = [];
  const say = (some: readonly Marked[], side: 0 | 1) =>
    some.map((look) => around[look]?.[side] ?? "").join("");
  for (let at = 0; at <= text.length; at += 1) {
    const isWithin = at < text.length && !/[\n\t]/.test(text.charAt(at));
    const own = isWithin ? (looks[at] ?? 0) : 0;
    const next = LOOKS.filter((look) => (own & bitOf(look)) !== 0);
    const other = open.findIndex((look, index) => next[index] !== look);
    const same = other === -1 ? open.length : other;
    if (same < open.length || same < next.length) {
      whole +=
        text.slice(from, at) +
        say(open.slice(same).toReversed(), 1) +
        say(next.slice(same), 0);
      from = at;
      open = next;
    }
  }
  return whole + text.slice(from);
}

/** `text` without what `marks` has at a place: a mark, and what it begins or ends. */
function bareOf(
  text: string,
  marks: ReadonlyMap<number, { readonly length: number; readonly bit: number }>,
): MarkedText {
  let bare = "";
  let looks = 0;
  const all: number[] = [];
  for (let at = 0; at < text.length;) {
    const mark = marks.get(at);
    if (mark === undefined) {
      bare += text.charAt(at);
      all.push(looks);
    } else {
      looks += mark.bit;
    }
    at += mark?.length ?? 1;
  }
  return { text: bare, looks: all };
}

/** `text`, whose looks stand between two marks of one, in a line. */
export function readMarks(text: string): MarkedText {
  const marks = new Map<number, { length: number; bit: number }>();
  for (const look of LOOKS) {
    const name = `(?:${NAMES[look].join("|")})`;
    const pair = new RegExp(
      String.raw`(\[${name}\])(?:(?!\[/?${name}\])[^\n])+(\[/${name}\])`,
      "gi",
    );
    for (const { index, 0: whole, 1: open, 2: close } of text.matchAll(pair)) {
      const [before, behind] = [open?.length ?? 0, close?.length ?? 0];
      const bit = bitOf(look);
      marks.set(index, { length: before, bit });
      marks.set(index + whole.length - behind, { length: behind, bit: -bit });
    }
  }
  return bareOf(text, marks);
}

/** The words of `text`, without its marks. */
export function wordsOf(text: string): string {
  const { text: words, looks } = readMarks(text);
  // Raised and lowered words read as others where nothing sets them so.
  return written(
    { text: words, looks },
    { sup: ["^(", ")"], sub: ["_(", ")"] },
  );
}

/** `words` between the signs of `looks`. */
export function signed(
  words: string,
  looks: Readonly<Partial<Record<Marked, boolean>>>,
): string {
  const own = LOOKS.filter((look) => looks[look] === true);
  const side = (at: 0 | 1) => own.map((look) => SIGNS[look]?.[at]).join("");
  return side(0) + words + side(1);
}

/** `text` without its signs. */
export function unsigned(text: string): string {
  return text.replaceAll(SIGN, "");
}

/** `text`, whose looks stand between signs. */
function readSigns(text: string): MarkedText {
  return bareOf(
    text,
    new Map(
      Array.from(text.matchAll(SIGN), ({ index, 0: sign }) => {
        const place = sign.charCodeAt(0) - FIRST_SIGN;
        const bit = 1 << (place >> 1);
        return [index, { length: 1, bit: place % 2 === 0 ? bit : -bit }];
      }),
    ),
  );
}

/** Whether a character of `marked` has `look`. */
export function hasLook({ looks }: MarkedText, look: Marked): boolean {
  return looks.some((own) => (own & bitOf(look)) !== 0);
}

/**
 * Whether each character of `marked` that says something has `look`: also its
 * punctuation, where it holds nothing else.
 */
export function isWholly({ text, looks }: MarkedText, look: Marked): boolean {
  const saying = SAYING.test(text) ? SAYING : /\S/;
  return looks.every(
    (own, at) => (own & bitOf(look)) !== 0 || !saying.test(text.charAt(at)),
  );
}

/**
 * `marked` with each look on words and punctuation alone: on no space beside
 * them, no number or letter that they begin with, no line to write on, and
 * nothing that is no text. What a cell has as a whole, and the colour of a
 * whole line, marks no words.
 */
export function settled(
  { text, looks }: MarkedText,
  isCell = false,
): MarkedText {
  const own = [...looks];
  const clear = (from: number, to: number, look?: Marked) => {
    for (let at = from; at < to; at += 1) {
      own[at] = look === undefined ? 0 : (own[at] ?? 0) & ~bitOf(look);
    }
  };
  for (const { 0: line, index: from } of text.matchAll(LINE)) {
    const to = from + line.length;
    if (!own.slice(from, to).some(Boolean)) {
      continue;
    }
    const indent = Math.max(line.search(/\S/), 0);
    const head = behindHead(line.slice(indent));
    const start = from + indent + head;
    clear(from, start);
    for (const { 0: loss, index } of line.matchAll(LOSS)) {
      clear(from + index, from + index + loss.length);
    }
    const rest = { text: text.slice(start, to), looks: own.slice(start, to) };
    for (const look of LOOKS) {
      const isLost = look === "strike" || look === "color";
      if ((isCell || isLost) && isWholly(rest, look)) {
        clear(start, to, look);
        continue;
      }
      let at = start;
      while (at < to) {
        const begin = at;
        while (at < to && ((own[at] ?? 0) & bitOf(look)) !== 0) {
          at += 1;
        }
        const words = text.slice(begin, at);
        if (/[^\s_]/.test(words)) {
          clear(begin, begin + words.search(/\S/), look);
          clear(begin + words.trimEnd().length, at, look);
        } else {
          clear(begin, at, look);
        }
        at += 1;
      }
    }
  }
  return { text, looks: own };
}

/** `text`, which has signs, with each look on words alone. */
export function settledSigns(text: string, isCell = false): string {
  return written(settled(readSigns(text), isCell), SIGNS);
}

/** `text`, which has signs, with the marks `marks` in their place. */
export function withMarks(text: string, marks: Around): string {
  return written(readSigns(text), marks);
}
