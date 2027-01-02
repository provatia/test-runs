/**
 * The options in a pasted text, each behind its letter: on a line of its own,
 * beside one another, or in columns that are read downwards.
 */

import { lettersOf } from "../plain-question.ts";
import type { PartsOf } from "./parts.ts";
import { withoutPlaces } from "./places.ts";

/** A line of a text, as far as options are concerned. */
export interface Row {
  /** What it says, without a space before it or behind it. */
  readonly words: string;
  /** Whether an empty line stands before it. */
  readonly followsBlank: boolean;
  /**
   * What it is: a line that may be of an option; one with a number, as the
   * next question has; one that closes a question, as that of its answer does;
   * or another that is of no option.
   */
  readonly kind: "text" | "counted" | "closing" | "other";
}

/** Options that stand together, from a letter in one line up to another line. */
export interface Options {
  /** What each says, in the order of their letters. */
  readonly texts: readonly string[];
  /** Whether small letters stand before them. */
  readonly isSmall: boolean;
  /** Where the first of them begins in its line. */
  readonly at: number;
  /** The line that they end before. */
  readonly end: number;
  /** Their lines as they are written, with each option on one of its own. */
  readonly written: readonly string[];
  /** The sentence that asks for one of its words, where they mark those. */
  readonly sentence?: string;
  /** Whether nothing shows which words they mark. */
  readonly areUnseen?: boolean;
}

/** A letter with which an option may begin. */
interface Mark {
  readonly row: number;
  /** Where it stands in its line, and where what it marks does. */
  readonly at: number;
  readonly behind: number;
  /** Its place in the alphabet, from 0. */
  readonly place: number;
  readonly isSmall: boolean;
  /** Whether it begins its line, or stands behind a gap in it. */
  readonly isApart: boolean;
  /**
   * The place of the letter that follows it at once and is written alike, as
   * in `E. S. Suryadi`, or `NaN`.
   */
  readonly initial: number;
  /** Whether a full stop stands before it, as behind `Dr.`. */
  readonly isBehindStop: boolean;
  /** How it is written: `(A)`, or `a.`. */
  readonly form: string;
}

/** The number of a statement or a question, such as `12.`, `12)`, or `(12).`. */
export const NUMBERED = /^\(?(\d{1,3})(?:\)\.?|\.)\s*(?=[^\d.]|$)/;

/** The letter of an option that begins a line, such as `A.`, `b)`, or `(C)`. */
export const LETTERED = /^\(?([A-Za-z])[.)](?:\s+|(?![A-Za-z][.)])|$)/;

/**
 * Such a letter wherever an option may begin: at the beginning of a line, or
 * behind a space or a sign that ends a sentence. An initial, which another
 * follows at once, is none, nor is one of a series, as in `(a), (b), dan (c)`;
 * but a comma or a semicolon behind a space, or alone behind the letter that
 * begins its line, is an option.
 */
const LETTER =
  /(?<=^|\s|[\u2026?!:]|\.\.)(\(?)([A-Za-z])([.)])(?![A-Za-z][.)]|(?:(?<!^\(?[A-Za-z][.)])|(?=[,;]\s*\S))[,;])\s*/g;

/** What the words end with that ask for one of the options behind them. */
const ASKED = /(?:[\u2026?!]|[\u2026.]\.)\s*$/;

/** What the words end with that options may follow, or a list. */
export const NAMED = /(?:[\u2026?!:]|[\u2026.]\.)\s*$/;

/** What a question ends with that each of its options completes. */
const COMPLETED = /(?<!\p{L})(?:adalah|ialah|yaitu|yakni)\s*$/iu;

/** How many words of a sentence letters mark at least. */
export const LEAST_PARTS = 3;

/** What begins with no capital, or with a letter that has none. */
const UNCAPPED = /^["'(\u2018\u201c]*[\p{Ll}\p{Lo}]/u;

/** What ends as a sentence does. */
const ENDED = /[.!?]["')\u2019\u201d]*$/;

/** The letter of a first option, which begins a line or stands behind those. */
export const FIRST_OPTION =
  /(?:^|[\u2026?!:]|\.\.)\s*\(?A[.)](?![A-Za-z][.)])/i;

/** The boxes and circles to tick, those of the fonts of signs among them. */
export const BOXES = String.raw`\u2610\u25a1\u25cb\u2b1c\uf06f\uf0a3\uf0a8`;

/** The signs of a tick, and those of a cross, in the same way. */
export const TICKS = String.raw`\u2713\u2714\u2611\u2705\uf0fc\uf0fe`;
export const CROSSES = String.raw`\u2715-\u2718\u2612\u274c\uf0fb\uf0fd`;

/** The bullets of a list, but for the dashes, which may be a minus. */
const BULLETS = String.raw`\u2022\u25cf\u25aa`;

/** What a line begins with that goes on with none before it. */
const NEW = new RegExp(
  String.raw`^(?:["'(\u2018\u201c]*\p{Lu}|[${BULLETS}\u2013-]\s)`,
  "u",
);

/** The box behind the words of an option, for candidates to tick. */
const BOX = new RegExp(String.raw`(?<=[\p{L}\p{N}][.)]?)\s+[${BOXES}]$`, "u");

/**
 * The box before the letter of an option, or the bullet that begins its line,
 * which may be any sign, of a font of signs, with a tab behind it.
 */
const BEFORE_LETTER = new RegExp(
  String.raw`(?:(?<!\S)(?:[${BOXES}]|\[\s*\]|\(\s*\))|^(?:[${BULLETS}]\s|(?:o|[^\p{L}\p{N}\s${TICKS}${CROSSES}])\t))\s*(?=\(?[A-Za-z][.)]\s)`,
  "gu",
);

/** The comma between an option and the one beside it. */
const COMMA = /(?<=[^\s,;])[,;]$/;

/** What a line begins with that heads a part: `B.`, or `II.`. */
const HEADED = /^\(?(?:[a-z]|[ivx]+)[.)]/i;

/** How much of the width of a text a line takes at least that has no room. */
const FULL = 0.8;

/**
 * Whether the line of `words` had no room for the first word of `next`, in a
 * text whose lines are broken off at `width`.
 */
function isBroken(words: string, next: string, width: number): boolean {
  const [first = ""] = next.split(" ", 1);
  return withoutPlaces(`${words} ${first}`).length > width * FULL;
}

/**
 * The letters in `words`, the line `row`, with which an option may begin. An
 * initial is none: a letter at once behind one that is set apart, or behind one
 * written alike that is not. Nor is one behind which nothing stands, the end
 * of a name such as `Vitamin A.`, unless the words of `next`, the line behind
 * it, begin with no letter of their own.
 */
function marksIn(words: string, row: number, next = ""): readonly Mark[] {
  const goesOn = next !== "" && marksIn(next, 0)[0]?.at !== 0;
  return Array.from(words.matchAll(LETTER), (found) => {
    const [whole, open = "", letter = "", close = ""] = found;
    const { index: at } = found;
    const isSmall = letter === letter.toLowerCase();
    // Enough of what stands before it to show a gap or a full stop.
    const before = words.slice(Math.max(at - 2, 0), at);
    return {
      row,
      at,
      behind: at + whole.length,
      place: letter.toUpperCase().charCodeAt(0) - 65,
      isSmall,
      isApart: /^$|\t$|\s\s$/.test(before),
      isBehindStop: /\.\s?$/.test(before),
      form: `${open}${isSmall ? "a" : "A"}${close}`,
    };
  })
    .map((mark, index, { [index + 1]: other }) => {
      const isWritten = mark.behind === other?.at && mark.form === other.form;
      return { ...mark, initial: isWritten ? other.place : NaN };
    })
    .filter(({ at, behind, isApart, form }, index, { [index - 1]: before }) => {
      const isInitial =
        at === before?.behind &&
        (before.isApart || (!isApart && form === before.form));
      return !isInitial && (isApart || goesOn || behind < words.length);
    });
}

/**
 * `line` without the boxes or the bullets before the letters of its options.
 * Where the first letter has none, they stand behind the words of each.
 */
export function unboxed(line: string): string {
  return line.search(BEFORE_LETTER) < line.search(LETTER)
    ? line.replaceAll(BEFORE_LETTER, "")
    : line;
}

/** `line` in pieces, each but the first from a letter that is set apart. */
export function piecesOf(line: string): readonly string[] {
  const starts = marksIn(line, 0)
    .filter(({ at, isApart }) => isApart && at > 0)
    .map(({ at }) => at);
  return [0, ...starts].map((start, index) => line.slice(start, starts[index]));
}

/**
 * The options of `marks` in whatever order, up to a letter that is there
 * twice, if none is missing between them, and each that does not stand apart
 * follows the one before it.
 */
function complete(marks: readonly Mark[]): readonly Mark[] {
  const places = marks.map(({ place }) => place);
  const again = places.findIndex((place, at) => places.indexOf(place) < at);
  const once = again < 0 ? marks : marks.slice(0, again);
  return once.every(
    ({ place, isApart }, at) =>
      place < once.length &&
      (at === 0 || isApart || once[at - 1]?.place === place - 1),
  )
    ? once
    : [];
}

/**
 * The options of `marks` in columns that are read downwards, whose first is
 * `apart` and whose others stand behind a space alone. A few letters that
 * would be of such columns, or of a third that is not whole, are more often
 * initials.
 */
function inColumns(
  apart: readonly Mark[],
  marks: readonly Mark[],
): readonly Mark[] {
  const count = apart.length;
  const placed = apart.flatMap(({ row }, index) =>
    marks
      .filter((mark) => mark.row === row)
      .map((mark, column) => ({ mark, place: index + column * count })),
  );
  const others = placed.length - count;
  return (placed.length % count === 0 ||
    (others > 1 && others === count - 1)) &&
    placed.every(
      ({ mark, place }) => mark.place === place && place < placed.length,
    )
    ? placed.map(({ mark }) => mark)
    : [];
}

/** The options of `marks` whose letters follow one another. */
function inOrder(marks: readonly Mark[]): readonly Mark[] {
  const found: Mark[] = [];
  for (const mark of marks) {
    if (mark.place === found.length) {
      found.push(mark);
    }
  }
  return found;
}

/**
 * Whether the letters among `marks` that `placed` leaves out leave open which
 * are of options. One that stands apart does, and one that may be the option
 * it stands in, or one of the two behind that, unless an option that stands
 * apart has it. Any does where the last of `placed` does not stand apart, and
 * may be another such letter. The initials of a name behind its title do not.
 * A full stop before some of the letters of `placed` alone may be that of a
 * title: `D. Prof. E. S. Suryadi`. Letters that would be a second column beside
 * `placed` leave it open too, and so does one that stands there twice at once,
 * as behind `Vitamin C.`; or the next one, taken for an initial, where options
 * stand beside one another behind a space alone: `C. Vitamin A. D. iron`.
 */
function areOpen(marks: readonly Mark[], placed: readonly Mark[]): boolean {
  const last = placed.at(-1);
  const options = new Set(placed);
  const taken = new Set(
    placed.filter(({ isApart }) => isApart).map(({ place }) => place),
  );
  let option = 0;
  const isLeftOpen = marks.some((mark) => {
    if (options.has(mark)) {
      option = mark.place;
      return false;
    }
    const { row, at, place, isApart, initial, isBehindStop } = mark;
    const further = place - option;
    return (
      last !== undefined &&
      row <= last.row &&
      ((isApart && at > 0) ||
        (!(isBehindStop && (initial >= 0 || further === 0)) &&
          (!last.isApart ||
            (further >= 0 && further <= 2 && !taken.has(place)))))
    );
  });
  const within = placed.slice(1).filter(({ isApart }) => !isApart);
  const stopped = within.filter(({ isBehindStop }) => isBehindStop).length;
  const isTwice = within.some(({ place, initial }) => place === initial);
  const above = placed.findLast(({ row }) => row !== last?.row)?.row;
  const isNextTaken =
    within.some(({ row }) => row === above) &&
    marks.some(
      ({ row, initial }) => row === last?.row && initial === placed.length,
    );
  const areOfColumn = placed
    .slice(0, -1)
    .every(
      ({ row }, index) =>
        placed[index + 1]?.row !== row &&
        marks.some(
          (mark) =>
            mark.row === row &&
            !options.has(mark) &&
            [mark.place, mark.initial].includes(placed.length + index),
        ),
    );
  return (
    isLeftOpen ||
    isTwice ||
    isNextTaken ||
    areOfColumn ||
    (stopped > 0 && stopped < within.length)
  );
}

/**
 * Where the last option of a question ends, of which the line before `from` of
 * `rows` is. A line behind it is of it that begins as no other line does; or
 * any, where the one before is broken off at the width of the text; or all of
 * them, where the answer follows.
 */
function endOf(rows: readonly Row[], from: number, width: number): number {
  let to = from;
  for (
    let row = rows[to];
    row?.kind === "text" && !row.followsBlank && !HEADED.test(row.words);
    row = rows[to]
  ) {
    to += 1;
  }
  const goesOn = rows
    .slice(from - 1, to)
    .findIndex(
      ({ words }, index, { [index + 1]: next }) =>
        next === undefined ||
        (NEW.test(next.words) && !isBroken(words, next.words, width)),
    );
  return rows[to]?.kind === "closing" ? to : from + goesOn;
}

/**
 * The width at which the lines of `rows` are broken off, as those that a PDF
 * copies are; or `Infinity`, where a line holds a whole paragraph.
 */
export function widthOf(rows: readonly Row[]): number {
  const width = rows.reduce(
    (most, { words }) => Math.max(most, withoutPlaces(words).length),
    0,
  );
  const areBroken = rows.some(({ words }, index) => {
    const { words: next = "" } = rows[index + 1] ?? {};
    return /^\p{Ll}+(?![\p{L}.)])/u.test(next) && isBroken(words, next, width);
  });
  return areBroken ? width : Infinity;
}

/** What the line behind `row` of `rows` says, if it may go on from that. */
function goingOn(rows: readonly Row[], row: number): string {
  const next = rows[row + 1];
  return next?.kind === "text" && !next.followsBlank ? next.words : "";
}

/** The letters in the line `row` of `rows` with which an option may begin. */
function marksAt(rows: readonly Row[], row: number): readonly Mark[] {
  return marksIn(rows[row]?.words ?? "", row, goingOn(rows, row));
}

/** The letter of the first option in the line of `words`, if one is there. */
function firstOf(words: string, marks: readonly Mark[]): Mark | undefined {
  const firsts = marks.filter(({ place }) => place === 0);
  return (
    firsts.findLast(({ isApart }) => isApart) ??
    firsts.find(({ at }) => ASKED.test(words.slice(0, at))) ??
    firsts.find(({ at }) => NAMED.test(words.slice(0, at))) ??
    firsts.at(-1)
  );
}

/**
 * The letters from `first` on that are written as it is or set apart, up to
 * those of other options or the next question; and whether options that are set
 * apart follow in the same one. A line with a number is of an option that
 * itself counts lines.
 */
function lettersFrom(
  rows: readonly Row[],
  first: Mark,
): { readonly letters: readonly Mark[]; readonly areFollowed: boolean } {
  const begin = rows[first.row];
  const isAlike = (mark: Mark) => mark.isApart || mark.form === first.form;
  const letters = marksAt(rows, first.row).filter(
    (mark) => mark.at >= first.at && isAlike(mark),
  );
  let isListing = NUMBERED.test(begin?.words.slice(first.behind) ?? "");
  let isParted = false;
  let at = first.row + 1;
  for (
    let row = rows[at];
    row?.kind === "text" || (row?.kind === "counted" && isListing);
    row = rows[at]
  ) {
    const marks = marksAt(rows, at).filter(isAlike);
    const [option] = marks;
    // Words behind an empty line may be of another question.
    isParted = option?.at !== 0 && (isParted || row.followsBlank);
    if (isParted && !first.isApart && begin?.kind !== "counted") {
      break;
    }
    const { words } = row;
    const other = marks.find(
      (mark) =>
        mark.place === 0 &&
        (mark.isApart || !first.isApart || NAMED.test(words.slice(0, mark.at))),
    );
    if (other !== undefined) {
      return { letters, areFollowed: other.isApart };
    }
    if (option?.at === 0) {
      isListing = NUMBERED.test(words.slice(option.behind));
    }
    letters.push(...marks.filter(({ isApart }) => isApart || !isParted));
    at += 1;
  }
  return { letters, areFollowed: false };
}

/**
 * The letters of the options that begin in the line `from` of `rows`, in the
 * order in which they stand, if some do there: those that stand apart, where
 * none of these is missing, or else those that follow one another.
 */
function placedAt(rows: readonly Row[], from: number): readonly Mark[] {
  const { words = "" } = rows[from] ?? {};
  const first = firstOf(words, marksAt(rows, from));
  if (first === undefined) {
    return [];
  }
  const { letters, areFollowed } = lettersFrom(rows, first);
  const apart = complete(
    letters.filter((mark) => mark.isApart || mark === first),
  );
  const placed =
    [
      inColumns(apart, letters),
      apart,
      complete(letters),
      inOrder(letters),
    ].find((way) => way.length > 1) ?? [];
  const last = placed.at(-1) ?? first;
  const asking = words.slice(0, first.at);
  // What begins with a letter is an option, and those behind it its words.
  const isOfSentence =
    !first.isApart &&
    !ASKED.test(asking) &&
    (areFollowed ||
      LETTERED.test(asking) ||
      (placed.length < LEAST_PARTS && !last.isApart && !NAMED.test(asking)));
  return isOfSentence || areOpen(letters, placed) ? [] : placed;
}

/** `texts` without the `end` that each of them has, or each up to `to`. */
function without(
  texts: readonly string[],
  end: RegExp,
  to?: number,
): readonly string[] {
  return texts.slice(0, to).every((text) => end.test(text))
    ? texts.map((text) => text.replace(end, ""))
    : texts;
}

/** The letter of the option at `index`, from 0. */
export function letterOf(index: number, isSmall = false): string {
  return String.fromCharCode((isSmall ? 97 : 65) + index);
}

/**
 * How many words of the sentence that they stand in the letters `placed` may
 * mark, as in "The boy go (A) to school (B) every day (C).", or 0: behind the
 * words `asking`, and before one of `texts` each. They do where nothing but
 * the end of the sentence stands behind the last. They may unless they stand
 * apart, or behind what asks for one of them, or before capitals or numbers
 * alone; and letters with a full stop only in what ends as a sentence does.
 */
function markedBy(
  placed: readonly Mark[],
  texts: readonly string[],
  asking: string,
): number {
  const [first, ...others] = placed;
  const { length } = placed;
  if (first === undefined || others.every(({ isApart }) => isApart)) {
    return 0;
  }
  const last = texts.at(-1) ?? "";
  if (/^\p{P}+$/u.test(last) && texts.some((text) => /\p{L}/u.test(text))) {
    return length < LEAST_PARTS ? 0 : length;
  }
  if (NAMED.test(asking) || COMPLETED.test(asking)) {
    return 0;
  }
  // A letter with nothing behind it begins no option.
  const next = letterOf(length, first.isSmall);
  if (last.endsWith(first.form.replace(/a/i, next))) {
    return length + 1 < LEAST_PARTS ? 0 : length + 1;
  }
  const mayGoOn =
    texts.some((text) => UNCAPPED.test(text)) &&
    (first.form.endsWith(")") || ENDED.test(last));
  return mayGoOn && length >= LEAST_PARTS ? length : 0;
}

/**
 * The options that begin in the line `from` of `rows`, if some do there, in a
 * text whose lines are broken off at `width`, with the marked words `parts` of
 * its sentences.
 */
export function optionsAt(
  rows: readonly Row[],
  from: number,
  width: number,
  parts: PartsOf,
): Options | undefined {
  const sentence = withoutPlaces(rows[from]?.words ?? "");
  const marked = parts.get(lettersOf(sentence));
  if (marked !== undefined) {
    const { words = "" } = rows[from] ?? {};
    return { ...marked, at: 0, end: from + 1, written: [], sentence: words };
  }
  const placed = placedAt(rows, from);
  const [first] = placed;
  const [before, last] = placed.slice(-2);
  if (first === undefined || before === undefined || last === undefined) {
    return undefined;
  }
  const wordsIn = (row: number) => rows[row]?.words ?? "";
  // The last counts as many lines as the one before it.
  const counted = rows
    .slice(before.row + 1, last.row)
    .filter(({ kind }) => kind === "counted").length;
  const isBare = last.behind === wordsIn(last.row).length;
  let behind = last.row + (isBare && goingOn(rows, last.row) !== "" ? 2 : 1);
  while (rows[behind]?.kind === "counted" && behind - last.row <= counted) {
    behind += 1;
  }
  const end = endOf(rows, behind, width);
  const linesOf = ({ row }: Mark, index: number, at: number) => {
    const { row: until = end, at: to = 0 } = placed[index + 1] ?? {};
    return [
      wordsIn(row).slice(at, until === row ? to : undefined),
      ...rows.slice(row + 1, until).map(({ words }) => words),
      ...(until === row ? [] : [wordsIn(until).slice(0, to)]),
    ]
      .map((line) => line.trim())
      .filter((line) => line !== "");
  };
  const texts = placed
    .map((mark, index) => ({
      place: mark.place,
      text: linesOf(mark, index, mark.behind).join(" "),
    }))
    .toSorted((one, another) => one.place - another.place)
    .map(({ text }) => text);
  const asking =
    first.at === 0 ? wordsIn(from - 1) : wordsIn(from).slice(0, first.at);
  const count = markedBy(placed, texts, asking);
  if (count > 0) {
    const { isSmall } = first;
    return {
      texts: Array.from({ length: count }, (_none, index) =>
        letterOf(index, isSmall),
      ),
      isSmall,
      at: 0,
      end,
      written: [],
      sentence: rows
        .slice(from, end)
        .map(({ words }) => words)
        .join(" "),
      areUnseen: true,
    };
  }
  const areBeside = placed.some(({ row }, at) => row === placed[at + 1]?.row);
  return {
    texts: without(areBeside ? without(texts, COMMA, -1) : texts, BOX),
    isSmall: first.isSmall,
    at: first.at,
    end,
    written: placed.flatMap((mark, index) => linesOf(mark, index, mark.at)),
  };
}
