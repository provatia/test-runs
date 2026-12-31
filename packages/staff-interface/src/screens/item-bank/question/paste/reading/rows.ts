/**
 * The questions of a spreadsheet, a row each. A row of headings says what each
 * column holds. Without one they stand in this order: the number, the text,
 * the options, what the line of an answer states, and the explanation.
 */
import { ANSWER_COLUMN, EXPLANATION, STATED } from "./answers.ts";
import { type Block, blockOf, unreadOf } from "./blocks.ts";
import { lineOf } from "./lines.ts";
import { ASKED, letterOf } from "./options.ts";

/** The cells of a row, of which some may have several lines. */
type Cells = readonly string[];

/**
 * The rows of cells that `text` holds, as a spreadsheet copies them: a cell
 * of several lines, or with a quotation mark, stands in quotation marks.
 */
export function rowsOf(text: string): readonly Cells[] {
  const rows: string[][] = [[]];
  for (const [, quoted, plain = "", after] of `${text}\n`.matchAll(
    /(?:"((?:[^"]|"")*)"(?=[\t\n])|([^\t\n]*))([\t\n])/g,
  )) {
    rows.at(-1)?.push((quoted?.replaceAll('""', '"') ?? plain).trim());
    if (after !== "\t") {
      rows.push([]);
    }
  }
  return rows.filter((row) => row.some((cell) => cell !== ""));
}

/** `text` with each such cell on one line, as the lines of a text are read. */
export function onLines(text: string): string {
  return text.replaceAll(
    /(?<=^|[\t\n])"((?:[^"]|"")*)"(?=[\t\n]|$)/g,
    (quoted, cell: string, at: number) =>
      /[\t\n]|""/.test(cell) &&
      (text[at - 1] === "\t" || text[at + quoted.length] === "\t")
        ? cell.replaceAll('""', '"').replaceAll(/\s+/g, " ")
        : quoted,
  );
}

/** A row of a sheet, by what its cells are. */
interface SheetRow {
  readonly number: string;
  readonly text: string;
  readonly options: Cells;
  readonly answer: string;
  readonly explanation: string;
}

/** The number of a question, alone in its cell. */
const COUNTED = /^(\d+)[.)]?$/;

function blockOfRow(row: SheetRow): Block {
  const { number, text, options, answer, explanation } = row;
  // An empty cell between two options would give those after it the letters
  // of others; the ones at the end are of rows with more options.
  const count = options.findLastIndex((cell) => cell !== "") + 1;
  if (count > 0 && answer !== "" && !STATED.test(answer)) {
    return unreadOf([text, ...options, answer]);
  }
  const counted = COUNTED.exec(number);
  const named = EXPLANATION.exec(explanation);
  const texts = options.slice(0, count);
  const lines = texts.map((cell) => lineOf(cell));
  const lettered = lines.flatMap(({ letter }, index) =>
    letter === letterOf(index) ? [letter] : [],
  );
  const areLettered = lettered.length === count;
  const block = blockOf({
    number: counted === null ? undefined : Number(counted[1]),
    text: text.split("\n"),
    ...(count > 0 && {
      options: {
        texts: areLettered ? lines.map(({ rest }) => rest) : texts,
        isSmall: false,
      },
    }),
    answers: answer.split("\n"),
    explanation: explanation
      .slice(named?.[1] === undefined ? 0 : named[0].length)
      .split("\n"),
  });
  // A letter in one cell alone is an initial: `B. J. Habibie`.
  return block.kind === "question" && !areLettered && lettered.length > 1
    ? { ...block, lettered }
    : block;
}

/** Whether `cell` names a column of explanations. */
function headsExplanations(cell: string): boolean {
  return EXPLANATION.exec(cell)?.[0] === cell && cell !== "";
}

/** What heads a column that is of no option, each with what the column holds. */
const HEADS = {
  number: /^(?:no|nomor|number)(?:\.|(?:\.?\s+(?:soal|urut)))?$/i,
  text: /^(?:(?:(?:butir|isi|naskah|pokok|rumusan|teks|uraian)\s+)?(?:soal|pertanyaan)(?:\s+pilihan\s+ganda)?|questions?(?:\s+text)?|stem)$/i,
  explanation: { test: headsExplanations },
  answer: {
    test: (cell: string) =>
      ANSWER_COLUMN.test(cell) || /^(?:correct|solution)$/i.test(cell),
  },
} as const;

/** What heads the column of an option, by its letter. */
const OPTION_HEAD =
  /^(?:(?:answer|choice|jawaban|opsi|option|pilihan)\s+)?\(?([a-t])[.)]?$/i;

/** The kinds of columns that are of no option. */
type Kind = keyof typeof HEADS;

/** Where a sheet holds what, by its headings. */
interface Columns {
  readonly places: ReadonlyMap<Kind, number>;
  /** The place of each option in the order of their letters. */
  readonly options: readonly number[];
  /** The headings of the columns that hold something else. */
  readonly others: Cells;
  /** Whether no two columns hold the same, and no option is missing. */
  readonly isClear: boolean;
}

/**
 * What the headings `heads` say of the columns, if they are any: one that
 * names the options, the answers, or the explanations beside one that names the
 * questions, or both of the first two without it.
 */
function columnsBy(heads: Cells): Columns | undefined {
  const places = new Map<Kind, number>();
  const options: number[] = [];
  const others: string[] = [];
  let isClear = true;
  for (const [index, head] of heads.entries()) {
    const letter = OPTION_HEAD.exec(head)?.[1]?.toUpperCase();
    const kind = (Object.keys(HEADS) as Kind[]).find((each) =>
      HEADS[each].test(head),
    );
    if (letter !== undefined) {
      const place = letter.charCodeAt(0) - 65;
      isClear &&= options[place] === undefined;
      options[place] = index;
    } else if (kind !== undefined) {
      isClear &&= !places.has(kind);
      places.set(kind, index);
    } else if (head !== "") {
      others.push(head);
    }
  }
  const [hasText, hasAnswer] = [places.has("text"), places.has("answer")];
  const areOptions = Object.keys(options).length > 1;
  return (hasText && (areOptions || hasAnswer || places.has("explanation"))) ||
    (areOptions && hasAnswer)
    ? {
        places,
        options,
        others,
        isClear:
          isClear && hasText && Object.keys(options).length === options.length,
      }
    : undefined;
}

/** Whether `row` has options or an answer beneath the headings `heads`. */
export function isWholeQuestion(heads: Cells, row: Cells = []): boolean {
  const { places, options = [] } = columnsBy(heads) ?? {};
  return [...options, places?.get("answer") ?? NaN].some(
    (place) => (row[place] ?? "") !== "",
  );
}

/** The blocks of `rows` beneath headings, after what these leave out. */
function headedBlocks(
  { places, options, others, isClear }: Columns,
  rows: readonly Cells[],
): readonly Block[] {
  if (!isClear) {
    return rows.map(unreadOf);
  }
  const read = rows.map((row) => {
    const cellOf = (kind: Kind) => row[places.get(kind) ?? NaN] ?? "";
    return {
      number: cellOf("number"),
      text: cellOf("text"),
      options: options.map((place) => row[place] ?? ""),
      answer: cellOf("answer"),
      explanation: cellOf("explanation"),
    };
  });
  const blocks = read.map(blockOfRow);
  return others.length === 0 ? blocks : [unreadOf(others), ...blocks];
}

/** What may be the level or the points of a question, in a cell of its own. */
const MEASURE =
  /^(?:\d+(?:[.,]\d+)?|[cl]\d|mudah|sedang|sukar|sulit|easy|medium|hard|hots|lots|mots)$/i;

/** Whether a column among the options of `rows` measures the questions. */
function areMeasured(rows: readonly SheetRow[]): boolean {
  const width = Math.max(...rows.map(({ options }) => options.length));
  const areMeasures = Array.from({ length: width }, (_none, place) =>
    rows.every(({ options }) => MEASURE.test(options[place] ?? "")),
  );
  return (
    areMeasures.includes(true) &&
    rows.some(({ options }) =>
      options.some((cell) => cell !== "" && !MEASURE.test(cell)),
    )
  );
}

/**
 * The blocks of `rows` without headings, whose last column is that of the
 * answers, or that of the explanations where the answers then stand in more
 * rows. A row whose first words may be a topic or a level is not read: they
 * ask nothing, and are one word, or stand in another row too, or a cell behind
 * them asks. None is where a column may hold the points or the level of each.
 */
function plainBlocks(rows: readonly Cells[]): readonly Block[] {
  const answered = (from: number) =>
    rows
      .map((row) => row.at(from) ?? "")
      .filter((cell) => STATED.test(cell) && !MEASURE.test(cell)).length;
  const isExplained = answered(-2) > answered(-1);
  const read = rows.map((row) => {
    const [first = "", ...others] = row;
    const [text = "", ...cells] = COUNTED.test(first) ? others : row;
    const explanation = isExplained ? (cells.pop() ?? "") : "";
    const answer = cells.pop() ?? "";
    return { number: first, text, options: cells, answer, explanation };
  });
  const asks = (cell: string) => ASKED.test(cell);
  const seen = new Set<string>();
  const repeated = new Set<string>();
  for (const { text } of read) {
    (seen.has(text) ? repeated : seen).add(text);
  }
  const areOpen =
    areMeasured(read) ||
    (isExplained && read.every(({ explanation }) => MEASURE.test(explanation)));
  return read.map((row) => {
    const { text, options } = row;
    const isOpen =
      areOpen ||
      (!asks(text) &&
        (!/\s/.test(text) || repeated.has(text) || options.some(asks)));
    return isOpen ? unreadOf([text, ...options]) : blockOfRow(row);
  });
}

/** The blocks of `rows`, or `undefined` where none shows a question to each. */
export function blocksOfRows(
  rows: readonly Cells[],
): readonly Block[] | undefined {
  const [heads = [], ...others] = rows;
  const columns = columnsBy(heads);
  const blocks =
    columns === undefined ? plainBlocks(rows) : headedBlocks(columns, others);
  return columns !== undefined || blocks.some(({ kind }) => kind === "question")
    ? blocks
    : undefined;
}
