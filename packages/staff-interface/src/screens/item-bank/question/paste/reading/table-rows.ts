/**
 * Where a table of statements stands in rows of cells, each of whose
 * statements belongs in one of its columns, such as "Benar" and "Salah", and
 * what tells it from any other table.
 */
import { asRead } from "../../answers/asked.ts";
import { MAX_COLUMNS } from "../../answers/statements.ts";
import { ANSWER, ANSWER_COLUMN, EXPLANATION, STATED } from "./answers.ts";
import { headsAnswers } from "./keys.ts";
import { BOXES, CROSSES, LETTERED, TICKS } from "./options.ts";
import {
  namesOf,
  type Stated,
  type StatementTable,
} from "./statement-table.ts";

/**
 * The most cells in a row: a number, a statement, one for each column, the
 * answer, and the reason.
 */
export const MAX_CELLS = 4 + MAX_COLUMNS;

type Cells = readonly string[];

/** A table of statements, and where it stands. */
export interface FoundTable {
  readonly table: StatementTable;
  /** The place of the statement in each row. */
  readonly at: number;
  /** The row that it ends before. */
  readonly end: number;
}

/** A tick, also a letter in its place, or the one that Wingdings has for it. */
const TICK = new RegExp(`^[${TICKS}\\u221a\\u00fcv]$`, "iu");

/** A cross, which marks a cell, or says that its statement is none of it. */
const CROSS = new RegExp(`^[${CROSSES}\\u00d7x]$`, "iu");

/** A cell with nothing in it, or with the dots or the box to write on. */
const EMPTY = new RegExp(
  String.raw`^[\s.\u2026_\u2013\u2014()[\]${BOXES}-]*$`,
  "u",
);

/** The number or the letter of a statement, alone in its cell. */
const LABEL = /^\(?(\d{1,3}|[a-z]|[ivx]{2,5})[.)]?$/i;

/** The number or the letter of a statement, before it in its cell. */
const LABELLED = /^\(?(\d{1,3}|[a-z]|[ivx]{2,5})[.)]\s*(?=\D)/i;

/** The Roman numbers from one on, as statements are counted by them. */
const ROMAN = "i ii iii iv v vi vii viii ix x xi xii xiii xiv xv".split(" ");

/** What a heading says of statements that says nothing of these. */
const PLAIN_HEAD =
  /^(?:(?:no|nomor|number|pernyataan|statements?|soal|butir|items?|kalimat|sentences?|berikut|the|following)(?!\p{L})[\s.:/-]*)*$/iu;

/** What a heading says of statements that are each to be judged. */
const JUDGED_HEAD = /^(?:pernyataan|statements?)(?!\p{L})/iu;

/** What heads a column in which candidates or teachers write something else. */
const REMARK =
  /(?<!\p{L})(?:alasan|bukti|catatan|keterangan|koreksi|pembahasan|pembetulan|penjelasan|perbaikan|bobot|nilai|poin|skor|comments?|corrections?|evidence|explanations?|justifications?|notes?|points?|reasons?|remarks?|scores?)(?:nya)?(?!\p{L})/iu;

/** The names of answers that a column of them has without naming them itself. */
const PAIRS = [
  ["Benar", "Salah"],
  ["B", "S"],
  ["True", "False"],
  ["T", "F"],
] as const;

/** Whether `words` are a tick or a cross, and nothing else. */
export function isTick(words: string): boolean {
  return TICK.test(words) || CROSS.test(words);
}

/** `cell` as a text has it: ticks are all the same, and a box is nothing. */
export function plainCell(cell: string): string {
  return TICK.test(cell)
    ? "\u2713"
    : CROSS.test(cell)
      ? "\u2717"
      : EMPTY.test(cell)
        ? ""
        : cell;
}

/** Whether `cell` says something. */
function isSaying(cell: string): boolean {
  return !isTick(cell) && !EMPTY.test(cell);
}

/** The answers that `cell` has for candidates to circle one: `Benar / Salah`. */
function choicesIn(cell: string): readonly string[] {
  const choices = cell
    .split(/\s*\/\s*|\s+(?:atau|or|[\u2013-])\s+/i)
    .map(asRead);
  return choices.length > 1 &&
    choices.every((each) => /^\p{L}+(?: \p{L}+){0,2}$/u.test(each))
    ? choices
    : [];
}

/** Whether `one` and `other` read the same, whatever their capitals. */
function areAlike(one: Cells, other: Cells): boolean {
  const [read, against] = [one, other].map((cells) =>
    cells.map((cell) => asRead(cell).toLowerCase()).join("\t"),
  );
  return read === against;
}

/** Whether statements are counted from the label `one` to `next`. */
function follows(one: string, next: string): boolean {
  const [before, behind] = [one.toLowerCase(), next.toLowerCase()];
  return (
    Number(behind) === Number(before) + 1 ||
    (`${before}${behind}`.length === 2 &&
      behind.charCodeAt(0) === before.charCodeAt(0) + 1) ||
    (ROMAN.includes(before) &&
      ROMAN.indexOf(behind) === ROMAN.indexOf(before) + 1)
  );
}

/** Whether `words` name an answer or an explanation, and are no statement. */
function namesAnswer(words: string): boolean {
  return (
    ANSWER.test(words) ||
    headsAnswers(words) ||
    EXPLANATION.exec(words)?.[1] !== undefined
  );
}

/** Whether `cells` hold options, and head no table: `A. Venus`, `B. Mars`. */
function areOptions(cells: Cells): boolean {
  return cells.filter((cell) => LETTERED.test(cell)).length > 1;
}

/**
 * Whether one of `columns` states the letters of those before it, or their
 * points: the row is a question with its options, and with its answer.
 */
function haveAnswer(columns: Cells): boolean {
  return columns.some((column, place) => {
    const letters = column.toUpperCase().match(/(?<!\p{L})\p{L}(?!\p{L})/gu);
    return (
      place > 1 &&
      STATED.test(column) &&
      letters?.every((letter) => letter.charCodeAt(0) - 65 < place) === true
    );
  });
}

/** Where the cells of a table stand in the rows that hold it. */
interface Span {
  /** The empty cells before them, where questions have their numbers. */
  readonly left: number;
  readonly width: number;
}

/**
 * The cells of a table in `row`, which may lack the last of them; or
 * `undefined` where it lacks more, or says something beside these.
 */
function cellsOf(row: Cells = [], { left, width }: Span): Cells | undefined {
  const end = left + width;
  return row.length > 1 &&
    row.length >= end - 1 &&
    row.every((cell, index) => cell === "" || (index >= left && index < end))
    ? Array.from({ length: width }, (_none, index) => row[left + index] ?? "")
    : undefined;
}

/** The places of the columns that a row marks, by a tick or its name. */
interface Marked {
  readonly ticks: readonly number[];
  readonly crosses: readonly number[];
}

/** What the first rows of a table say of the others. */
interface Opening extends Pick<StatementTable, "columns" | "about">, Span {
  /** The place of the statement among the cells of its row. */
  readonly at: number;
  /** The row of headings, or none. */
  readonly heads: Cells;
  /** Whether nothing leaves open what the table holds. */
  readonly isWhole: boolean;
  /** How many statements show it to be one. */
  readonly least: number;
  /** What the cells behind a statement mark, if they say nothing else. */
  readonly marked: (cells: Cells) => Marked | undefined;
}

/** What cells mark that name one of `choices`, or all for candidates. */
function chosenFrom(choices: Cells): Opening["marked"] {
  const names = namesOf(choices);
  return ([cell = ""]) => {
    const [place, ...others] = names.get(asRead(cell).toLowerCase()) ?? [];
    return EMPTY.test(cell) || areAlike(choicesIn(cell), choices)
      ? { ticks: [], crosses: [] }
      : place === undefined || others.length > 0
        ? undefined
        : { ticks: [place], crosses: [] };
  };
}

/**
 * What cells mark that stand beneath `columns` in the `places` of these, and
 * beneath the answers at `key`, if there are any. Cells that all name their
 * columns, or have the same sign, are for candidates to mark.
 */
function markedBeneath(
  columns: Cells,
  places: readonly number[],
  key: number,
): Opening["marked"] {
  const names = namesOf(columns);
  const keyed = chosenFrom(columns);
  return (cells) => {
    const beneath = places.map((place) => cells[place] ?? "");
    const isNamed = beneath.map((cell, index) => {
      const [place, ...others] = names.get(asRead(cell).toLowerCase()) ?? [];
      return place === index && others.length === 0;
    });
    const [sign = ""] = beneath;
    const isForAll =
      isNamed.every(Boolean) ||
      (/^.$/su.test(sign) && beneath.every((cell) => cell === sign));
    const answer = keyed([cells[key] ?? ""]);
    if (
      answer === undefined ||
      (!isForAll &&
        beneath.some((cell, index) => isSaying(cell) && !isNamed[index]))
    ) {
      return undefined;
    }
    const having = (isIt: (cell: string, index: number) => boolean) =>
      isForAll
        ? []
        : beneath.flatMap((cell, index) => (isIt(cell, index) ? [index] : []));
    return {
      ticks: [
        ...having((cell, index) => TICK.test(cell) || isNamed[index] === true),
        ...answer.ticks,
      ],
      crosses: having((cell) => CROSS.test(cell)),
    };
  };
}

/** The columns of a table by the headings `beside` that of the statements. */
function columnsOf(
  beside: Cells,
): Pick<Opening, "columns" | "marked" | "isWhole"> {
  const places = beside.map((_head, place) => place);
  const keys = places.filter((at) => ANSWER_COLUMN.test(beside[at] ?? ""));
  const [key = -1] = keys.length === 1 ? keys : [];
  const others = places.filter((at) => at !== key);
  const chosen = others.filter((at) => !REMARK.test(beside[at] ?? ""));
  const columns = chosen.map((at) => asRead(beside[at] ?? ""));
  return {
    columns,
    marked: markedBeneath(columns, chosen, key),
    isWhole: chosen.length === others.length,
  };
}

/** The choices of the one column `beside` statements under `head`. */
function choicesOf(head: string, beside: string, cell: string): Cells {
  const [given, named] = [choicesIn(cell), choicesIn(beside)];
  if (given.length > 0) {
    return given;
  }
  if (named.length > 0) {
    return JUDGED_HEAD.test(head) ||
      chosenFrom(named)([cell])?.ticks.length === 1
      ? named
      : [];
  }
  const pair = PAIRS.find((names) =>
    names.some((name) => areAlike([name], [cell])),
  );
  return JUDGED_HEAD.test(head) && ANSWER_COLUMN.test(beside)
    ? (pair ?? [])
    : [];
}

/**
 * How a table of statements opens at the row `start` of `rows`, if one does:
 * with its headings, or, where these name in each row what candidates choose
 * from, with its first statement.
 */
function openingAt(rows: readonly Cells[], start: number): Opening | undefined {
  const { [start]: row = [], [start + 1]: below } = rows;
  const isNumber = (cell = "") => cell === "" || LABEL.test(cell);
  const [margin, number, words = ""] = below ?? [];
  const left =
    row[0] === "" && margin === "" && isNumber(number) && isSaying(words)
      ? 1
      : 0;
  const width = row.findLastIndex((cell) => cell !== "") + 1 - left;
  const heads = row.slice(left, left + width);
  const first = cellsOf(below, { left, width });
  if (width < 2 || first === undefined || areOptions(heads)) {
    return undefined;
  }
  const at = isNumber(first[0]) && isSaying(first[1] ?? "") ? 1 : 0;
  const head = heads[at] ?? "";
  const beside = heads.slice(at + 1);
  const [cell = ""] = first.slice(at + 1);
  const choices =
    beside.length === 1 ? choicesOf(head, beside[0] ?? "", cell) : [];
  const { columns, marked, isWhole } =
    choices.length > 0
      ? { columns: choices, marked: chosenFrom(choices), isWhole: true }
      : columnsOf(beside);
  const isCounted = LABEL.test(heads[0] ?? "");
  // The row reads as those beneath it do, and may be a statement itself.
  const isStatement =
    areAlike(beside, first.slice(at + 1)) && !PLAIN_HEAD.test(head);
  if (
    columns.length < 2 ||
    columns.length > MAX_COLUMNS ||
    new Set(columns.map((column) => column.toLowerCase())).size <
      columns.length ||
    !columns.every((column) => /\p{L}/u.test(column) && !isTick(column)) ||
    haveAnswer(columns) ||
    (isCounted && !isStatement)
  ) {
    return undefined;
  }
  const isSentence = isCounted || /[.!?\u2026]$/u.test(head);
  return {
    // That a cell names answers shows only where another names the same.
    least: isStatement || areAlike(choicesIn(cell), columns) ? 2 : 1,
    at,
    left,
    width,
    columns,
    marked,
    heads: isStatement ? [] : heads,
    about: isStatement || PLAIN_HEAD.test(head) ? "" : head,
    isWhole: isWhole && (!isStatement || isSentence),
  };
}

/** A statement as its row has it. */
interface Row extends Omit<Stated, "ticked">, Marked {
  readonly index: number;
  /** Whether the row holds nothing beside it. */
  readonly isBare: boolean;
}

/** The statement in `cells`, the row `index` of a table that opens so. */
function statementIn(
  cells: Cells | undefined,
  index: number,
  { at, marked }: Opening,
): Row | undefined {
  const text = cells?.[at] ?? "";
  const label = at === 1 ? (cells?.[0] ?? "") : "";
  const signs = marked(cells?.slice(at + 1) ?? []);
  return signs === undefined ||
    !isSaying(text) ||
    namesAnswer(text) ||
    (label !== "" && !LABEL.test(label))
    ? undefined
    : {
        ...signs,
        index,
        text,
        label:
          (at === 1 ? LABEL : LABELLED).exec(at === 1 ? label : text)?.[1] ??
          "",
        isBare: cells?.slice(at + 1).every((cell) => cell === "") ?? false,
      };
}

/** `rows` without the numbers or the letters that their texts begin with. */
function withoutLabels(rows: readonly Row[]): readonly Row[] {
  // One letter counts nothing: it may be the initial of a name.
  const first = rows.length === 1 ? /^1$/ : /^[1ai]$/i;
  const isCounted = rows.every(({ label }, index) =>
    index === 0
      ? first.test(label)
      : follows(rows[index - 1]?.label ?? "", label),
  );
  return rows.map((row) =>
    isCounted
      ? { ...row, text: row.text.replace(LABELLED, "") }
      : { ...row, label: "" },
  );
}

/**
 * Whether the columns are the options of questions, and the statements nothing
 * but their numbers: a sheet to answer on, or a key.
 */
function isAnswerSheet(columns: Cells, rows: readonly Row[]): boolean {
  return (
    columns.every(
      (column, index) =>
        column.toUpperCase() === String.fromCharCode(65 + index),
    ) && rows.every(({ text }) => LABEL.test(text))
  );
}

/**
 * The statements of the table that `opening` begins at the row `from`, and
 * where it ends. In a sheet each row has all its cells, so what stands beneath
 * a table may look like a statement without an answer: it is none behind an
 * empty row, or with a number that goes on from no other, or right above the
 * next headings or options.
 */
function statementsFrom(
  rows: readonly Cells[],
  from: number,
  opening: Opening,
  isSheet: boolean,
): { readonly found: readonly Row[]; readonly end: number } {
  const { at, heads } = opening;
  const found: Row[] = [];
  let end = from;
  let isNext = false;
  for (let index = from; index < rows.length; index += 1) {
    const cells = cellsOf(rows[index], opening);
    if (cells?.every((cell) => EMPTY.test(cell)) === true) {
      continue;
    }
    const row = statementIn(cells, index, opening);
    const last = found.at(-1);
    const goesOn =
      last === undefined ||
      (last.label === ""
        ? row?.label === "" && (!isSheet || index === end)
        : !isSheet || follows(last.label, row?.label ?? ""));
    isNext =
      (cells !== undefined && heads.length > 0 && areAlike(cells, heads)) ||
      (last?.label === "" && /^\(?a[.)]\s/i.test(cells?.[at] ?? ""));
    if (isNext || row === undefined || (row.isBare && !goesOn)) {
      break;
    }
    found.push(row);
    end = index + 1;
  }
  const areTicked = found.some(({ ticks }) => ticks.length > 0);
  while (isNext && found.length > 1 && found.at(-1)?.isBare === true) {
    end = found.pop()?.index ?? end;
    isNext = areTicked;
  }
  return { found, end };
}

/**
 * Whether `row`, which is none of a table, begins something else behind it: an
 * answer, options, another table, or, in the first cell alone, whatever a
 * sheet has there or a number begins.
 */
function beginsOther(
  row: Cells,
  at: number,
  isSheet: boolean,
  isOpening: () => boolean,
): boolean {
  const words = row.find((cell) => cell !== "") ?? "";
  const isAlone = row.slice(at + 1).every((cell) => cell === "");
  return (
    words === "" ||
    row.some((cell) => namesAnswer(cell) || ANSWER_COLUMN.test(cell)) ||
    areOptions(row) ||
    (at === 0 && row.length > 1 && LABEL.test(words)) ||
    (isAlone && (isSheet || LABEL.test(words) || LABELLED.test(words))) ||
    isOpening()
  );
}

/**
 * The row that a table ends before whose statements end before `end`, with
 * what goes on with it behind a row that says something else, behind an empty
 * line, or behind the lines of a statement that was broken off.
 */
function wholeEnd(
  rows: readonly Cells[],
  end: number,
  opening: Opening,
  isSheet: boolean,
): number {
  const isRow = (index: number) =>
    statementIn(cellsOf(rows[index], opening), index, opening) !== undefined;
  const at = opening.left + opening.at;
  let [behind, next] = [end, end];
  for (let row = rows[next]; row !== undefined; row = rows[next]) {
    const isGap = row.join("") === "" && row.length === 1 && isRow(next + 1);
    const isOpening = () => openingAt(rows, next) !== undefined;
    if (!isGap && beginsOther(row, at, isSheet, isOpening)) {
      break;
    }
    if (row.length > 1) {
      if (next !== behind && !isRow(next)) {
        break;
      }
      behind = next + 1;
    }
    next += 1;
  }
  return behind;
}

/**
 * The table of statements that begins at the row `start` of `rows`, which
 * `isSheet` if each line of the text has cells; `undefined` where none does.
 */
export function tableAt(
  rows: readonly Cells[],
  start: number,
  isSheet = false,
): FoundTable | undefined {
  const opening = openingAt(rows, start);
  if (opening === undefined) {
    return undefined;
  }
  const { left, at, columns, about, heads, least } = opening;
  const from = heads.length > 0 ? start + 1 : start;
  const { found, end } = statementsFrom(rows, from, opening, isSheet);
  const areTicked = found.some(({ ticks }) => ticks.length > 0);
  const areMarked =
    areTicked || found.some(({ crosses }) => crosses.length > 0);
  const behind = wholeEnd(rows, end, opening, isSheet);
  // Cells that say something else, and none that marks a column, are figures.
  const isOfFigures =
    !areMarked && behind > end && (rows[end]?.length ?? 0) > 1;
  if (found.length < least || isOfFigures || isAnswerSheet(columns, found)) {
    return undefined;
  }
  const statements = (at === 1 ? found : withoutLabels(found)).map(
    ({ label, text, ticks, crosses }, index) => ({
      label: label === "" ? String(index + 1) : label,
      text,
      ticked: areTicked ? ticks : crosses,
    }),
  );
  const labels = new Set(statements.map(({ label }) => label.toLowerCase()));
  const isWhole =
    opening.isWhole && behind === end && labels.size === statements.length;
  return {
    table: { columns, about, statements, isWhole },
    at: left + at,
    end: behind,
  };
}

/** The tables of statements in `rows`, each by its first row. */
export function tablesIn(
  rows: readonly Cells[],
): ReadonlyMap<number, FoundTable> {
  const isSheet = rows.every((row) => row.length > 1 || row[0] === "");
  const tables = new Map<number, FoundTable>();
  let index = 0;
  while (index < rows.length) {
    const found = tableAt(rows, index, isSheet);
    if (found !== undefined) {
      tables.set(index, found);
    }
    index = found?.end ?? index + 1;
  }
  return tables;
}
