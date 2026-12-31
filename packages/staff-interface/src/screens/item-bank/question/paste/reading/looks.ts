/**
 * The looks of words in a text that is read, on which nothing that is read may
 * depend: neither a question nor its key is another where a word is bold. The
 * text is read without its looks, and once more with a sign behind each word
 * that has one, or is beside what has, which says where the word stands. A
 * question has the looks of its words where both read it alike. Where they do
 * not, a third reading has the signs behind the words that have a look alone.
 */
import {
  bitOf,
  hasLook,
  isWholly,
  LOOKS,
  type MarkedText,
  marksOf,
  written,
} from "../marked.ts";
import type { PlainQuestion } from "../plain-question.ts";
import {
  ALL_LETTERS,
  behindOptions,
  EXPLAINED,
  EXPLANATION,
  isStated,
  JUDGEMENTS,
  saidIn,
} from "./answers.ts";
import type { Block } from "./blocks.ts";
import { headsAnswers, KEY, keyedOf } from "./keys.ts";
import { lineOf } from "./lines.ts";
import type { LeftOut } from "./marks.ts";
import { BOXES, CROSSES, LETTERED, NUMBERED, TICKS } from "./options.ts";
import {
  GREATEST_PLACE,
  PLACE,
  placeOf,
  withoutPlaces,
  writtenPlace,
} from "./places.ts";
import { judgedBy, type StatementTable } from "./statement-table.ts";
import { tablesIn } from "./table-rows.ts";

/**
 * A word, up to its last character that is neither punctuation nor a sign to
 * tick, but for a letter or a number with its full stop, which may begin an
 * option or a question.
 */
const LOOKED_WORD = new RegExp(
  String.raw`(?<!\S)(?!\(?(?:[A-Za-z]|\d{1,3})[.)]+(?!\S))\S*[^\s\p{P}${BOXES}${TICKS}${CROSSES}]`,
  "gu",
);

/** A word that a place may stand behind. */
interface PlacedWord {
  readonly from: number;
  readonly to: number;
  /** Where the word before it ends, and the next begins. */
  readonly around: readonly [from: number, to: number];
}

/** Those of `piece` from `first` on. */
function placedWords(piece: string, first = 0): readonly PlacedWord[] {
  const words = Array.from(
    piece.matchAll(LOOKED_WORD),
    ({ 0: { length }, index }) => ({ from: index, to: index + length }),
  ).filter(({ from }) => from >= first);
  return words.map(({ from, to }, index) => ({
    from,
    to,
    around: [
      words[index - 1]?.to ?? first,
      words[index + 1]?.from ?? piece.length,
    ],
  }));
}

/** How many words a line takes at most to say what it is. */
const SAYING_WORDS = 8;

/** The marks of a question; it has none of the looks that these two name. */
const MARKS = marksOf({ strike: "", color: "" });

/** `line` without the letter or the number that it begins with. */
function behindLabel(line: string): string {
  return line.replace(LETTERED, "").replace(NUMBERED, "").trim();
}

/**
 * `line`, and each of its cells, as a question may have it: also without what
 * it begins with, which names an option, a question, or an explanation.
 */
function isolated(
  line: string,
): readonly { readonly from: number; readonly words: string }[] {
  let end = -1;
  const cells = line.split("\t").map((cell) => {
    const from = end + 1;
    end = from + cell.length;
    return { from, cell };
  });
  return [{ from: 0, cell: line }, ...cells].flatMap(({ from, cell }) =>
    [LETTERED, NUMBERED, EXPLANATION, /^/].map((label) => {
      const words = cell.trim().replace(label, "").trim();
      return { from: from + cell.lastIndexOf(words), words };
    }),
  );
}

/**
 * Where the words of `line` begin that are of a question, and not of what
 * states its answer, also for the statements of `tables`, or names its
 * explanation.
 */
function wordsFrom(line: string, tables: readonly StatementTable[]): number {
  const { answer = behindOptions(line), keyed } = lineOf(line);
  const stated = answer ?? line;
  if (
    keyed !== undefined ||
    (headsAnswers(line) && behindLabel(line) === line) ||
    JUDGEMENTS.test(stated) ||
    keyedOf(stated, KEY) !== undefined ||
    tables.some((table) => judgedBy(stated, table) !== undefined)
  ) {
    return line.length;
  }
  if (answer === undefined) {
    const [name = "", behind] = EXPLANATION.exec(line) ?? [];
    return behind === undefined && !/^\p{Lu}/u.test(name)
      ? 0
      : name.length + wordsFrom(line.slice(name.length), tables);
  }
  return isStated(answer)
    ? line.length - saidIn(answer).reason.length
    : ALL_LETTERS.test(answer) || LETTERED.test(answer)
      ? line.length
      : line.length - answer.length;
}

/**
 * The words of `line` that a place may stand behind for a look: of a line of
 * `table`, those of its statement.
 */
function wordsOf(
  line: string,
  table: StatementTable | undefined,
  tables: readonly StatementTable[],
): readonly PlacedWord[] {
  const pieces = line.split(table === undefined ? EXPLAINED : "\t");
  let end = -1;
  return pieces.flatMap((piece) => {
    const from = end + 1;
    end = from + piece.length;
    const said = piece.trim();
    const isWords =
      table === undefined ||
      table.statements.some(({ text }) => text !== "" && said.endsWith(text));
    const words = isWords
      ? piece.indexOf(said) +
        (table === undefined ? wordsFrom(said, tables) : 0)
      : piece.length;
    return placedWords(piece, words).map((word) => ({
      from: from + word.from,
      to: from + word.to,
      around: [from + word.around[0], from + word.around[1]],
    }));
  });
}

/** What `value` holds, without places. */
function plainly(value: unknown): string {
  return withoutPlaces(JSON.stringify(value));
}

/**
 * The text of `marked` with its place behind each word that has a look, or has
 * one beside it if `areBeside`, but for the words by which a line says what it
 * is. A line that loses a look so, and not one of the whole line, goes to
 * `without`, as a question has it.
 */
function withPlaces(
  { text, looks }: MarkedText,
  areBeside: boolean,
  without: Set<string>,
): string {
  const lines = text.split("\n");
  const found = tablesIn(
    lines.map((line) => line.split("\t").map((cell) => cell.trim())),
  );
  const tables = Array.from(found.values(), ({ table }) => table);
  let current: ReturnType<typeof found.get>;
  let end = -1;
  return lines
    .map((line, row) => {
      const from = end + 1;
      end = from + line.length;
      current = found.get(row) ?? (row === current?.end ? undefined : current);
      if (!looks.slice(from, end).some(Boolean)) {
        return line;
      }
      const hasLooks = (word: PlacedWord) => {
        const [first, last] = areBeside ? word.around : [word.from, word.to];
        return looks.slice(from + first, from + last).some(Boolean);
      };
      const ends = wordsOf(line, current?.table, tables)
        .filter(hasLooks)
        .map(({ to }) => to);
      const said = plainly(lineOf(line.trim()));
      const placed = (first: number) => {
        let whole = "";
        let at = 0;
        for (const end of ends.slice(first)) {
          whole += line.slice(at, end) + writtenPlace(from + end);
          at = end;
        }
        return whole + line.slice(at);
      };
      const first =
        Array.from({ length: SAYING_WORDS }, (_none, at) => at).find(
          (at) => plainly(lineOf(placed(at).trim())) === said,
        ) ?? 0;
      const has = new Set(ends.slice(first));
      for (const { from: begin, words } of isolated(line)) {
        const own = {
          text: words,
          looks: looks.slice(from + begin, from + begin + words.length),
        };
        const isPlaced = placedWords(words).some(({ to }) =>
          has.has(begin + to),
        );
        if (
          !isPlaced &&
          LOOKS.some((look) => hasLook(own, look) && !isWholly(own, look))
        ) {
          without.add(words.replaceAll("\t", " "));
        }
      }
      return placed(first);
    })
    .join("\n");
}

/**
 * `words`, which were read with places in them, with the marks of the looks
 * that `marked` has there. A look that all of them have is none. One that no
 * question can have goes to `leftOut`, as does that of a line of `without`.
 */
function looked(
  words: string,
  marked: MarkedText,
  without: ReadonlySet<string>,
  leftOut: Set<LeftOut>,
): string {
  let text = "";
  let from = 0;
  const places: (readonly [at: number, place: number])[] = [];
  for (const { index, 0: digits } of words.matchAll(PLACE)) {
    text += words.slice(from, index);
    from = index + digits.length;
    places.push([text.length, placeOf(digits)]);
  }
  text += words.slice(from);
  const looks = Array<number>(text.length).fill(0);
  /** Follows both texts from a place on, for as long as they say the same. */
  const follow = (at: number, place: number, step: 1 | -1, end: number) => {
    const isSpace = (character: string) => /\s/.test(character);
    let there = step === 1 ? place : place - 1;
    for (let here = step === 1 ? at : at - 1; here !== end; here += step) {
      const [one, other] = [text.charAt(here), marked.text.charAt(there)];
      if (one !== other && !(isSpace(one) && isSpace(other))) {
        break;
      }
      looks[here] = marked.looks[there] ?? 0;
      there += step;
      while (isSpace(one) && isSpace(marked.text.charAt(there))) {
        there += step;
      }
    }
  };
  for (const [index, [at, place]] of places.entries()) {
    follow(at, place, -1, (places[index - 1]?.[0] ?? 0) - 1);
    follow(at, place, 1, places[index + 1]?.[0] ?? text.length);
  }
  let end = -1;
  for (const line of text.split("\n")) {
    const begin = end + 1;
    end = begin + line.length;
    if (without.has(line) && !looks.slice(begin, end).some(Boolean)) {
      leftOut.add("look");
    }
  }
  for (const look of LOOKS) {
    const isLost = look === "strike" || look === "color";
    if (
      hasLook({ text, looks }, look) &&
      (isLost || isWholly({ text, looks }, look))
    ) {
      if (isLost && !isWholly({ text, looks }, look)) {
        leftOut.add(look);
      }
      for (const [at, own] of looks.entries()) {
        looks[at] = own & ~bitOf(look);
      }
    }
  }
  return written({ text, looks }, MARKS);
}

/** `question`, which was read with places in it, with the looks of `marked`. */
function questionLooked(
  question: PlainQuestion,
  marked: MarkedText,
  without: ReadonlySet<string>,
  leftOut: Set<LeftOut>,
): PlainQuestion {
  const of = (words: string) => looked(words, marked, without, leftOut);
  const lineOf = <Line extends { readonly text: string }>(line: Line) => ({
    ...line,
    text: of(line.text),
  });
  const { text, options, judged, guide, explanation } = question;
  return {
    ...question,
    text: of(text),
    options: options.map(lineOf),
    ...(judged !== undefined && {
      judged: {
        columns: judged.columns.map(lineOf),
        statements: judged.statements.map(lineOf),
      },
    }),
    ...(guide !== undefined && { guide: of(guide) }),
    ...(explanation !== undefined && { explanation: of(explanation) }),
  };
}

/**
 * Which of `placed`, a reading with places, each of `blocks` is: none where
 * one more or one less reads as it does.
 */
function alikeIn(
  blocks: readonly Block[],
  placed: readonly Block[],
): ReadonlyMap<Block, Block | undefined> {
  const others = Map.groupBy(placed, plainly);
  return new Map(
    Array.from(
      Map.groupBy(blocks, (block) => JSON.stringify(block)),
      ([said, alike]) => ({ alike, found: others.get(said) ?? [] }),
    )
      .filter(({ alike, found }) => alike.length === found.length)
      .flatMap(({ alike, found }) =>
        alike.map((block, index) => [block, found[index]] as const),
      ),
  );
}

/** What `read` finds in `marked`, each question with the looks of its words. */
export function readLooked(
  marked: MarkedText,
  read: (text: string) => readonly Block[],
): readonly Block[] {
  const blocks = read(marked.text);
  if (!marked.looks.some(Boolean)) {
    return blocks;
  }
  const without = new Set<string>();
  const others = new Map<Block, Block | undefined>();
  const isLost = (block: Block) =>
    block.kind === "question" && !others.has(block);
  for (const areBeside of [true, false]) {
    if (marked.text.length <= GREATEST_PLACE && blocks.some(isLost)) {
      const placed = read(withPlaces(marked, areBeside, without));
      for (const [block, same] of alikeIn(blocks.filter(isLost), placed)) {
        others.set(block, same);
      }
    }
  }
  return blocks.map((block): Block => {
    if (block.kind === "unread") {
      return block;
    }
    const same = others.get(block);
    const leftOut = new Set(block.leftOut);
    if (same?.kind !== "question") {
      return { ...block, leftOut: [...leftOut.add("look")] };
    }
    const question = questionLooked(same.question, marked, without, leftOut);
    return { ...block, question, leftOut: [...leftOut] };
  });
}
