/**
 * The questions that a text holds, written as teachers write them in a
 * document: a text with an optional number, options that begin with a letter,
 * a line with the letter of the right one, or with each letter and its
 * points, and before or after that line an explanation; or the rows of a
 * spreadsheet, each of the text, the options, what such a line states, and
 * the explanation.
 */
import { isPoints, MAX_OPTIONS } from "../answers/asked.ts";
import { isBlank, type PlainQuestion } from "./plain-question.ts";

/** The most blocks of a text that are read. */
export const MAX_BLOCKS = 200;

/** What a paste into a field of plain text leaves out. */
export type LeftOut = "picture" | "formula" | "table";

/**
 * What stands in a text for what was left out of it there, in each language
 * of the interface, since a text begun in one may be read in the other.
 */
const MARKS: Readonly<Record<string, LeftOut>> = {
  "[picture]": "picture",
  "[gambar]": "picture",
  "[formula]": "formula",
  "[rumus]": "formula",
  "[table]": "table",
  "[tabel]": "table",
};

/** What a block of a text was read as. */
export type Block =
  | {
      readonly kind: "question";
      readonly question: PlainQuestion;
      readonly leftOut: readonly LeftOut[];
    }
  /** One that is no question, by its first words. */
  | { readonly kind: "unread"; readonly start: string };

/** The words of a block that is no question that name it. */
const START_WORDS = 8;

/** A number before a question, such as `12.` or `(12)`. */
export const NUMBERED = /^\(?(\d{1,3})[.)]\s*(?=\D|$)/;

/** A letter before an option, such as `A.`, `b)`, or `(C)`. */
export const LETTERED = /^\(?([A-Za-z])[.)](?:\s+|(?![A-Za-z][.)])|$)/;

/** An option's letter and its points, such as `A5`, `A=5`, or `A 5`. */
const GIVEN = String.raw`([a-z])\s*(?:=\s*)?(\d+(?:[.,]\d+)?)`;

/** Nothing but such letters, each with its points. */
const ALL_GIVEN = String.raw`(?:${GIVEN}[\s,;]*)+$`;

/** Nothing but the letter of an option, such as `B`, `(b)`, or `B.`. */
const ONE_LETTER = String.raw`\(?[a-z][.)]*$`;

/**
 * What names an answer before it is stated. A line that begins so and then
 * states no letter is of the answer too, since it must not be read to
 * candidates as the end of the last option.
 */
export const ANSWER = new RegExp(
  String.raw`^(?:\p{L}+\s+){0,2}(?:answer|jawaban|kunci)(?:\s+\p{L}+){0,2}?(?:\s*[:=]\s*|\s+(?=${ONE_LETTER}|${ALL_GIVEN}))`,
  "iu",
);

/** What states an answer and nothing else: a letter, or the points. */
const STATED = new RegExp(`^(?:${ONE_LETTER}|${ALL_GIVEN})`, "i");

/**
 * What names an explanation before it, with what the name ends in: a colon, a
 * full stop, a dash, or the line. Without one the name may be the first word
 * of a sentence.
 */
export const EXPLANATION =
  /^(?:pembahasan|penjelasan|explanation)(?![\p{L}\p{N}])(?:(?:\s+(?:soal|jawaban|nomor|no\.?|for|question|answer|\d{1,3}))*\s*([:=.]|[\u2013\u2014-](?=\s)|$))?\s*/iu;

/** What heads the column of the answer in a spreadsheet. */
const ANSWER_COLUMN =
  /^(?:\p{L}+\s+){0,2}(?:answer|key|jawaban|kunci)(?:\s+\p{L}+){0,2}$/iu;

/** What stands between two options on one line, or before an explanation. */
const BETWEEN =
  /(?:\t|(?<=\s)\s)(?=\(?[A-Za-z][.)])|\s(?=(?:Pembahasan|Penjelasan|Explanation)\s*:)/;

/** The asterisks that stand for bold where a line begins with it. */
const BOLD = /^(\*{1,2})(?=\S)(.+?)\1/;

/** A line that holds something, and what its first words say it is. */
interface Line {
  readonly words: string;
  /** Whether an empty line stands before it. */
  readonly followsBlank: boolean;
  /** The number it begins with. */
  readonly number?: number | undefined;
  /** The letter it begins with, as a capital. */
  readonly letter?: string | undefined;
  /** What stands after its number or its letter, or else the whole. */
  readonly rest: string;
  /** What it states as the answer, if it is the line of one. */
  readonly answer?: string | undefined;
}

/** A block as it is being read. */
interface Reading {
  /** The number before it, if it has one. */
  readonly number: number | undefined;
  readonly text: string[];
  readonly options: string[];
  /** The letter of its answer, or else what the line of the answer states. */
  answer?: string;
  /** The lines of its explanation, once that has begun. */
  explanation?: string[];
  /** The last number before a line of its explanation. */
  step?: number | undefined;
  /** Whether its text counts anew, as one that lists statements does. */
  isCounting: boolean;
}

/** The letter of the option at `index`, from 0. */
function letterOf(index: number): string {
  return String.fromCharCode(65 + index);
}

/** `text` without the marks of what was left out, which `leftOut` takes. */
function unmarked(text: string, leftOut: Set<LeftOut>): string {
  return text
    .replaceAll(/\[[a-z]+\]/gi, (found) => {
      const kind = MARKS[found.toLowerCase()];
      if (kind === undefined) {
        return found;
      }
      leftOut.add(kind);
      return "";
    })
    .replaceAll(/[^\S\n]+/g, " ")
    .trim();
}

/** The points that `answer` states, by the letter of their option. */
function pointsIn(answer: string): ReadonlyMap<string, string> {
  return new Map(
    [
      ...(new RegExp(`^${ALL_GIVEN}`, "i").test(answer)
        ? answer.matchAll(new RegExp(GIVEN, "gi"))
        : []),
    ].flatMap(([, letter = "", points = ""]) =>
      isPoints(points) ? [[letter.toUpperCase(), points]] : [],
    ),
  );
}

/**
 * The block of `lines`, `options`, what is stated as the `answer`, and the
 * lines of its `explanation`.
 */
function blockOf(
  lines: readonly string[],
  options: readonly string[],
  answer = "",
  explanation: readonly string[] = [],
): Block {
  const leftOut = new Set<LeftOut>();
  const points = pointsIn(answer);
  const paragraphs = (written: readonly string[]) =>
    written
      .map((line) => unmarked(line, leftOut))
      .filter((line) => line !== "")
      .join("\n");
  const text = paragraphs(lines);
  const texts = options.map((option, index) => ({
    id: letterOf(index),
    text: unmarked(option, leftOut),
    points: points.get(letterOf(index)),
  }));
  if (
    isBlank(text) ||
    texts.length < 2 ||
    texts.length > MAX_OPTIONS ||
    texts.some((option) => isBlank(option.text))
  ) {
    const words = [...lines, ...options].join(" ").trim().split(/\s+/);
    return {
      kind: "unread",
      start: words.slice(0, START_WORDS).join(" "),
    };
  }
  const right = texts.find(({ id }) => id === answer.toUpperCase())?.id;
  const explained = paragraphs(explanation);
  return {
    kind: "question",
    question: {
      text,
      options: texts,
      ...(right && { right }),
      ...(explained && { explanation: explained }),
    },
    leftOut: [...leftOut],
  };
}

/** The letter that `stated` is or begins with, or else `stated`. */
function letterIn(stated: string): string {
  return /^\(?([a-z])\)?(?:[.)].*)?$/i.exec(stated)?.[1] ?? stated;
}

/** The line of `words`, which stand in one, are trimmed, and are not empty. */
function lineOf(words: string, followsBlank: boolean): Line {
  const counted = NUMBERED.exec(words);
  const lettered = LETTERED.exec(words);
  const answered = ANSWER.exec(words);
  return {
    words,
    followsBlank,
    number: counted === null ? undefined : Number(counted[1]),
    letter: lettered?.[1]?.toUpperCase(),
    rest: words.slice((counted ?? lettered)?.[0].length ?? 0),
    answer: answered === null ? undefined : words.slice(answered[0].length),
  };
}

/** The lines of `text`, two options that stand on one being two. */
function linesOf(text: string): readonly Line[] {
  let followsBlank = false;
  return text
    .split(/\r?\n/)
    .flatMap((line) => line.trim().replace(BOLD, "$2").split(BETWEEN))
    .flatMap((piece) => {
      const words = piece.trim();
      const read = words === "" ? [] : [lineOf(words, followsBlank)];
      followsBlank = words === "";
      return read;
    });
}

/**
 * What ends the options that stand after the line `index` of `lines` as those
 * of a question do: the line of an answer, an explanation, or neither; or
 * `undefined` where none stand there. Statements counted from 1 may stand
 * before them.
 */
function endOfOptions(
  lines: readonly Line[],
  index: number,
): "answer" | "explanation" | "neither" | undefined {
  let options = 0;
  let statements = 0;
  let end: "answer" | "explanation" | "neither" = "neither";
  let next = index + 1;
  for (let line = lines[next]; line !== undefined; line = lines[next]) {
    const { words, number, letter, answer } = line;
    next += 1;
    if (letter === letterOf(options)) {
      options += 1;
    } else if (answer !== undefined || EXPLANATION.test(words)) {
      end = answer === undefined ? "explanation" : "answer";
      break;
    } else if (number === statements + 1 && options === 0) {
      statements += 1;
    } else if (number !== undefined || letter === letterOf(0)) {
      break;
    }
  }
  return options > 1 ? end : undefined;
}

/** The blocks of `text`, written in lines. */
function blocksOfLines(text: string): readonly Block[] {
  const lines = linesOf(text);
  const blocks: Block[] = [];
  let reading: Reading | undefined;
  const end = () => {
    if (reading !== undefined) {
      const { text: asked, options, answer, explanation } = reading;
      blocks.push(
        blockOf(asked, options, answer && letterIn(answer), explanation),
      );
    }
    reading = undefined;
  };
  /** The number of the last question that had one. */
  let last: number | undefined;
  /**
   * Whether the line at `index` ends the explanation of `current` as another
   * question. What stands there may itself be counted, or go through the
   * options by their letters. So a question that has a number is followed by
   * the next number, but for a step of the explanation; by another, only
   * where an answer or an explanation of its own shows it to be a question.
   * One without a number is followed by what stands after an empty line, but
   * for the line of its answer, or by the line before the next options.
   */
  const endsExplanation = (
    current: Reading,
    { number, letter, answer, followsBlank }: Line,
    index: number,
  ): boolean => {
    if (letter !== undefined) {
      return false;
    }
    const isOwn = () => {
      const closed = endOfOptions(lines, index);
      return (
        closed === "explanation" ||
        (closed === "answer" && current.answer !== undefined)
      );
    };
    if (number === undefined) {
      return (
        current.number === undefined &&
        ((followsBlank &&
          answer === undefined &&
          current.explanation !== undefined &&
          current.explanation.length > 0) ||
          (lines[index + 1]?.letter === letterOf(0) && isOwn()))
      );
    }
    return number === (current.number ?? NaN) + 1
      ? current.step !== current.number ||
          endOfOptions(lines, index) !== undefined
      : isOwn();
  };
  /** Whether `line`, at `index`, begins another question after `current`. */
  const isNext = (current: Reading, line: Line, index: number): boolean => {
    const { number, followsBlank } = line;
    if (current.explanation !== undefined) {
      return endsExplanation(current, line, index);
    }
    if (current.answer !== undefined) {
      return true;
    }
    if (current.options.length > 0) {
      return (
        number !== undefined || (followsBlank && current.options.length > 1)
      );
    }
    // A question without options lets the next begin, but one that lists
    // numbered statements counts them from 1.
    const next = (last ?? NaN) + 1;
    return (
      number !== undefined &&
      !current.isCounting &&
      (number === next || (followsBlank && (current.number ?? 0) < number))
    );
  };
  /** Takes `line` as one of the explanation of `current`. */
  const explain = (current: Reading, { words, number, answer }: Line): void => {
    if (current.answer === undefined && answer !== undefined) {
      const letter = letterIn(answer);
      if (STATED.test(letter)) {
        current.answer = letter;
        if (STATED.test(answer)) {
          return;
        }
      }
    }
    current.step = number ?? current.step;
    (current.explanation ??= []).push(words);
  };
  for (const [index, line] of lines.entries()) {
    const { words, number, letter, rest, answer } = line;
    const isOpen =
      reading !== undefined &&
      reading.options.length > 0 &&
      reading.explanation === undefined;
    const named = isOpen ? EXPLANATION.exec(words) : null;
    if (reading !== undefined && isOpen && answer !== undefined) {
      reading.answer = answer;
    } else if (
      reading !== undefined &&
      named !== null &&
      (named[1] !== undefined ||
        (/^\p{Lu}/u.test(words) && !endsExplanation(reading, line, index)))
    ) {
      reading.explanation = [];
      const explained = words.slice(named[0].length);
      if (explained !== "") {
        explain(reading, lineOf(explained, false));
      }
    } else if (
      reading !== undefined &&
      reading.answer === undefined &&
      reading.explanation === undefined &&
      letter === letterOf(reading.options.length)
    ) {
      reading.options.push(rest);
    } else if (reading === undefined || isNext(reading, line, index)) {
      end();
      reading = {
        number,
        text: [number === undefined ? words : rest],
        options: [],
        isCounting: false,
      };
      last = number ?? last;
    } else if (reading.explanation !== undefined) {
      explain(reading, line);
    } else if (reading.options.length > 0) {
      reading.options.push(`${reading.options.pop() ?? ""} ${words}`);
    } else {
      reading.isCounting ||= number !== undefined;
      reading.text.push(words);
    }
  }
  end();
  return blocks;
}

/**
 * The rows of cells that `text` holds, as a spreadsheet copies them: a cell
 * of several lines, or with a quotation mark, stands in quotation marks.
 */
function rowsOf(text: string): readonly (readonly string[])[] {
  const rows: string[][] = [[]];
  for (const [, quoted, plain = "", after] of `${text}\n`.matchAll(
    /(?:"((?:[^"]|"")*)"(?=[\t\r\n])|([^\t\r\n]*))(\t|\r?\n)/g,
  )) {
    rows.at(-1)?.push((quoted?.replaceAll('""', '"') ?? plain).trim());
    if (after !== "\t") {
      rows.push([]);
    }
  }
  return rows.filter((row) => row.some((cell) => cell !== ""));
}

/** The block of a row of `cells`, whose first may be its number. */
function blockOfRow(cells: readonly string[], explanation: string): Block {
  const [asked = "", ...options] = /^\d+[.)]?$/.test(cells[0] ?? "")
    ? cells.slice(1)
    : cells;
  const answer = options.pop() ?? "";
  if (answer !== "" && !STATED.test(answer)) {
    return blockOf([cells.join(" ")], []);
  }
  // An empty cell between two options would give those after it the letters
  // of others; the ones at the end are of rows with more options.
  const count = options.findLastIndex((cell) => cell !== "") + 1;
  const named = EXPLANATION.exec(explanation);
  return blockOf(
    asked.split("\n"),
    options.slice(0, count).map((cell, index) => {
      const lettered = LETTERED.exec(cell);
      return lettered?.[1]?.toUpperCase() === letterOf(index)
        ? cell.slice(lettered[0].length)
        : cell;
    }),
    letterIn(answer),
    explanation
      .slice(named?.[1] === undefined ? 0 : named[0].length)
      .split("\n"),
  );
}

/** Whether `cell` names a column of explanations. */
function namesExplanation(cell: string): boolean {
  return EXPLANATION.exec(cell)?.[0] === cell && cell !== "";
}

/**
 * The blocks of `rows`, whose last column is that of the answer, but for one
 * of explanations. That one has the place its heading has, or is the last
 * where the answers then stand in more rows than they do otherwise. The
 * heading is no block.
 */
function blocksOfRows(rows: readonly (readonly string[])[]): readonly Block[] {
  const [first = [], ...others] = rows;
  const without = (row: readonly string[], column: number | undefined) =>
    column === undefined ? row : row.toSpliced(column, 1);
  const answers = (row: readonly string[], column: number | undefined) =>
    STATED.test(without(row, column).at(-1) ?? "");
  const headed = first.findIndex(namesExplanation);
  const isHeaded = headed !== -1 && !answers(first, headed);
  const body =
    isHeaded || first.some((cell) => ANSWER_COLUMN.test(cell)) ? others : rows;
  const answered = (column: number | undefined) =>
    body.filter((row) => answers(row, column)).length;
  const column = [...(isHeaded ? [headed] : []), undefined, -1].reduce(
    (best, each) => (answered(each) > answered(best) ? each : best),
  );
  const isHeading =
    answered(column) > 0 &&
    (ANSWER_COLUMN.test(without(first, column).at(-1) ?? "") ||
      (column !== undefined && namesExplanation(first.at(column) ?? "")));
  return (isHeading ? others : rows).map((row) =>
    blockOfRow(
      without(row, column),
      column === undefined ? "" : (row.at(column) ?? ""),
    ),
  );
}

/** The blocks of `text`, in their order. */
export function blocksOf(text: string): readonly Block[] {
  const rows = rowsOf(text);
  const isSpreadsheet = rows.every(
    ([first = "", ...others]) => others.length > 2 && !LETTERED.test(first),
  );
  return rows.length > 0 && isSpreadsheet
    ? blocksOfRows(rows)
    : blocksOfLines(text);
}
