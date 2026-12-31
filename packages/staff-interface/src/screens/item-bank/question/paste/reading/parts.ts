/**
 * Sentences whose letters stand beside marked words, as in "The boy go (A) to
 * school (B) every day (C).", and ask for the part with the mistake. Where the
 * words are underlined, or look otherwise, they are the options.
 */
import {
  bitOf,
  isWholly,
  LOOKS,
  type Marked,
  type MarkedText,
  marksOf,
  written,
} from "../marked.ts";
import { lettersOf } from "../plain-question.ts";
import { lineOf } from "./lines.ts";
import { BOXES, CROSSES, LEAST_PARTS, NAMED, TICKS } from "./options.ts";

/** The marked words of a sentence, in the order of their letters. */
export interface Parts {
  readonly texts: readonly string[];
  /** Whether small letters mark them. */
  readonly isSmall: boolean;
}

/** Those of each such sentence, by the letters and digits of its line. */
export type PartsOf = ReadonlyMap<string, Parts>;

/** How many parts such a sentence has at most: the letters there are. */
const MOST_PARTS = 26;

/** A piece of a line. */
interface Piece {
  readonly from: number;
  readonly to: number;
}

/** A letter that may mark a part. */
interface Letter extends Piece {
  readonly letter: string;
}

/** The parts of a sentence, each with its letter. */
type Lettered = readonly (readonly [part: Piece, letter: Letter])[];

/** A letter in brackets, or before a bracket or a full stop. */
const BRACKETED =
  /\(([A-Za-z])\)|(?<![\p{L}\p{N}(])([A-Za-z])[.)](?![\p{L}\p{N}])/gu;

/** A capital alone, which may be a word, or end the sentence. */
const ALONE =
  /(?<![\p{L}\p{N}'\u2019(])([A-Z])(?![\p{L}\p{N}'\u2019)]|\.\s*\S)/gu;

/** A line of letters, as printed beneath the words that they mark. */
const BENEATH = /^\s*(?:\(?[A-Za-z][.)]?(?:\s+|$)){3,}$/;

/**
 * What each part has: a letter or a digit, or else any sign but those to tick,
 * which stand before options.
 */
const KINDS = [
  /[\p{L}\p{N}]/u,
  new RegExp(String.raw`[^\s${BOXES}${TICKS}${CROSSES}]`, "u"),
];

/** What may stand between a part and its letter. */
const BETWEEN = /^[\s\p{P}]*$/u;

/** The looks that may mark a part, the likeliest first. */
const MARKING: readonly Marked[] = [
  "underline",
  "strong",
  "em",
  "color",
  "strike",
];

/** Each of these looks with each kind of part. */
const LOOKED_KINDS = MARKING.flatMap((look) =>
  KINDS.map((kind) => [look, kind] as const),
);

/** The marks of an option, which has none of a look that no question has. */
const MARKS = marksOf({ strike: "", color: "" });

/** Whether `letters` are the first of the alphabet, in their order. */
function areInOrder(letters: readonly Letter[]): boolean {
  return letters.every(
    ({ letter }, place) =>
      letter.toUpperCase() === String.fromCharCode(65 + place),
  );
}

/** The letters that `pattern` finds in `text`. */
function lettersIn(text: string, pattern: RegExp): readonly Letter[] {
  return Array.from(text.matchAll(pattern), (found) => ({
    from: found.index,
    to: found.index + found[0].length,
    letter: found[1] ?? found[2] ?? "",
  }));
}

/** The letters of `line` that stand raised or lowered, each alone. */
function scriptedIn({ text, looks }: MarkedText): readonly Letter[] {
  const script = bitOf("sup") | bitOf("sub");
  const isScript = (at: number) => ((looks[at] ?? 0) & script) !== 0;
  return lettersIn(text, /([A-Za-z])/g).filter(
    ({ from, to }) => isScript(from) && !isScript(from - 1) && !isScript(to),
  );
}

/**
 * The words of `line` that have `look`, without `letters`; those between which
 * a space alone has not are together one piece if `areJoined`. Each has what
 * `kind` matches.
 */
function piecesWith(
  look: Marked,
  { text, looks }: MarkedText,
  letters: readonly Letter[],
  areJoined: boolean,
  kind: RegExp,
): readonly Piece[] {
  const kinds = Array.from({ length: text.length }, (_none, at) => {
    const isSpace = /\s/.test(text.charAt(at));
    const isMarked = ((looks[at] ?? 0) & bitOf(look)) !== 0;
    return isMarked ? (isSpace ? "_" : "x") : isSpace ? " " : ".";
  });
  for (const { from, to } of letters) {
    kinds.fill(".", from, to);
  }
  const pattern = areJoined ? /x(?:[x_ ]*x)?/g : /x(?:[x_]*x)?/g;
  return Array.from(
    kinds.join("").matchAll(pattern),
    ({ 0: { length }, index }) => ({
      from: index,
      to: index + length,
    }),
  ).filter(({ from, to }) => kind.test(text.slice(from, to)));
}

/**
 * The pieces of `text` behind each of which one of `letters` stands, or before
 * each if `isBefore`, in the order of the alphabet.
 */
function besideLetters(
  text: string,
  pieces: readonly Piece[],
  letters: readonly Letter[],
  isBefore: boolean,
): Lettered {
  const found: (readonly [Piece, Letter])[] = [];
  for (const piece of pieces) {
    const letter = letters.find(({ from, to }) =>
      isBefore
        ? to <= piece.from && BETWEEN.test(text.slice(to, piece.from))
        : piece.to <= from && BETWEEN.test(text.slice(piece.to, from)),
    );
    if (
      letter !== undefined &&
      areInOrder([...found.map(([, before]) => before), letter])
    ) {
      found.push([piece, letter]);
    }
  }
  return found;
}

/**
 * Whether `text` is a sentence around `found`, and no list. Behind words that
 * ask for one of several, letters before marked words begin a list; and letters
 * behind marked words may, unless the sentence goes on between them.
 */
function goesOn(text: string, found: Lettered, isBefore: boolean): boolean {
  const pieces = found
    .flat()
    .toSorted((one, another) => one.from - another.from);
  const isParted = pieces.some(({ to }, index) => {
    const { [index + 1]: { from } = { from: to } } = pieces;
    return !BETWEEN.test(text.slice(to, from));
  });
  const isAsking = NAMED.test(text.slice(0, found[0]?.[1].from));
  return isBefore ? isParted && !isAsking : isParted || !isAsking;
}

/** The parts of `line`, and the letter of each, if letters mark some there. */
function partsIn(line: MarkedText): Lettered {
  const { text } = line;
  const kinds = [
    { letters: lettersIn(text, BRACKETED), mayBeWords: false },
    { letters: scriptedIn(line), mayBeWords: false },
    { letters: lettersIn(text, ALONE), mayBeWords: true },
  ].filter(
    ({ letters: { length } }) => length >= LEAST_PARTS && length <= MOST_PARTS,
  );
  for (const { letters, mayBeWords } of kinds) {
    for (const [look, kind] of LOOKED_KINDS) {
      const within = mayBeWords ? [] : letters;
      const pieces = piecesWith(look, line, within, true, kind);
      const [found, ...others] = [false, true]
        .map((isBefore) => ({
          isBefore,
          found: besideLetters(text, pieces, letters, isBefore),
        }))
        .filter(
          ({ found: { length } }) =>
            length >= LEAST_PARTS && (mayBeWords || length === letters.length),
        );
      if (
        found !== undefined &&
        others.length === 0 &&
        goesOn(text, found.found, found.isBefore)
      ) {
        return found.found;
      }
    }
  }
  return [];
}

/** The parts of `line` that the letters of the line `beneath` it mark. */
function partsAbove(line: MarkedText, beneath: string): Lettered {
  const letters = BENEATH.test(beneath)
    ? lettersIn(beneath, /([A-Za-z])/g)
    : [];
  if (letters.length > MOST_PARTS || !areInOrder(letters)) {
    return [];
  }
  const pieces = LOOKED_KINDS.flatMap(([look, kind]) =>
    [false, true].map((areJoined) =>
      piecesWith(look, line, [], areJoined, kind),
    ),
  ).find(({ length }) => length > 0 && length === letters.length);
  return (pieces ?? []).map((piece, index) => [
    piece,
    { from: piece.to, to: piece.to, letter: letters[index]?.letter ?? "" },
  ]);
}

/** `line` with those of `letters` in brackets that stand alone or beneath it. */
function bracketed(line: MarkedText, letters: readonly Letter[]): MarkedText {
  let text = "";
  let looks: readonly number[] = [];
  let at = 0;
  for (const { from, to, letter } of letters) {
    const isScripted = line.looks[from] !== 0 && to > from;
    if (isScripted || to - from > 1) {
      continue;
    }
    const said = `${from === to ? " " : ""}(${letter})`;
    text += line.text.slice(at, from) + said;
    looks = [
      ...looks,
      ...line.looks.slice(at, from),
      ...Array.from(said, () => 0),
    ];
    at = to;
  }
  return {
    text: text + line.text.slice(at),
    looks: [...looks, ...line.looks.slice(at)],
  };
}

/** `piece` of `line` as an option has it, without a look of the whole. */
function optionOf(line: MarkedText, { from, to }: Piece): string {
  const text = line.text.slice(from, to);
  const looks = line.looks.slice(from, to);
  const bits = LOOKS.filter(
    (look) =>
      look !== "color" && look !== "strike" && !isWholly({ text, looks }, look),
  ).reduce((all, look) => all | bitOf(look), 0);
  const option = written(
    { text, looks: looks.map((own) => own & bits) },
    MARKS,
  );
  return option.replace(/[\s.,;:!?]+$/, "") || option;
}

/**
 * What stands between a sentence and options of its own, in {@link kindsOf}
 * the lines: behind an empty one may be another question, which only a number
 * tells.
 */
const OWN_OF_NUMBERED = /^[. ]*A/;
const OWN = /^\.* *A/;

/**
 * What each of `lines` is, in a character: a first option, `A`; an empty line,
 * a space; what begins a question or answers one, `|`; or other words, a full
 * stop.
 */
function kindsOf(lines: readonly MarkedText[]): string {
  return lines
    .map(({ text }) => {
      const { words, letter, number, answer, keyed } = lineOf(text.trim());
      return letter === "A"
        ? "A"
        : words === ""
          ? " "
          : (number ?? answer ?? keyed) === undefined
            ? "."
            : "|";
    })
    .join("");
}

/**
 * The parts of the sentences of `marked`, and `marked` with their letters in
 * brackets. One that options follow is a text about which these are.
 */
export function withParts(marked: MarkedText): {
  readonly marked: MarkedText;
  readonly parts: PartsOf;
} {
  const parts = new Map<string, Parts>();
  if (!marked.looks.some(Boolean)) {
    return { marked, parts };
  }
  let end = -1;
  const lines = marked.text.split("\n").map((text): MarkedText => {
    const from = end + 1;
    end = from + text.length;
    return { text, looks: marked.looks.slice(from, end) };
  });
  const kinds = kindsOf(lines);
  const said: MarkedText[] = [];
  for (let index = 0; index < lines.length; index += 1) {
    const { [index]: line = { text: "", looks: [] } } = lines;
    said.push(line);
    if (!line.looks.some(Boolean) || kinds.charAt(index) === "A") {
      continue;
    }
    const { [index + 1]: { text: beneath } = { text: "" } } = lines;
    const inline = partsIn(line);
    const found = inline.length > 0 ? inline : partsAbove(line, beneath);
    const isAbove = inline.length === 0 && found.length > 0;
    const behind = index + (isAbove ? 2 : 1);
    if (found.length === 0) {
      continue;
    }
    const own = kinds.charAt(index) === "|" ? OWN_OF_NUMBERED : OWN;
    if (own.test(kinds.slice(behind))) {
      continue;
    }
    const letters = found.map(([, letter]) => letter);
    const sentence = bracketed(line, letters);
    said[said.length - 1] = sentence;
    parts.set(lettersOf(sentence.text), {
      texts: found.map(([piece]) => optionOf(line, piece)),
      isSmall: letters.every(({ letter }) => /[a-z]/.test(letter)),
    });
    index = behind - 1;
  }
  return {
    marked: {
      text: said.map(({ text }) => text).join("\n"),
      looks: said.flatMap(({ looks }, index) =>
        index === 0 ? looks : [0, ...looks],
      ),
    },
    parts,
  };
}
