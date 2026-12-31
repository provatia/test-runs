/** What a block of a text is, as it is written: a question, or none. */
import { MAX_OPTIONS } from "../../answers/asked.ts";
import { identifierAt } from "../../answers/identifiers.ts";
import { isEmptyText, type PlainQuestion } from "../plain-question.ts";
import {
  ALL_LETTERS,
  ANSWER,
  isStated,
  JUDGEMENTS,
  pointsIn,
  saidOf,
} from "./answers.ts";
import { type LeftOut, unmarked } from "./marks.ts";
import { CROSSES, letterOf, NUMBERED, type Options, TICKS } from "./options.ts";
import { judgedBy, rightsOf, type StatementTable } from "./statement-table.ts";

/** What a block of a text was read as. */
export type Block =
  | {
      readonly kind: "question";
      /** The number before it, if it has one. */
      readonly number?: number | undefined;
      readonly question: PlainQuestion;
      /**
       * What is stated as its answer, where that leaves open which is right, or
       * what an option gives.
       */
      readonly unclear?: string | undefined;
      /** What is stated as its answer, where that is one letter alone. */
      readonly letter?: string | undefined;
      /**
       * The options of a row whose words begin with their own letter, where
       * those of others do not: it may be of the words, or stand before them.
       */
      readonly lettered?: readonly string[];
      readonly leftOut: readonly LeftOut[];
    }
  /** One that is no question, by its first words. */
  | {
      readonly kind: "unread";
      readonly start: string;
      /** Whether it is a whole sheet, which nothing heads. */
      readonly lacksHeadings?: boolean;
    };

/** What stands between two answers to one question, of which either may hold. */
export const OR = " / ";

/** The words of a block that is no question that name it. */
const START_WORDS = 8;

/** The number that an answer begins with, where options are counted. */
const NUMBER_FIRST = /^\(?(\d{1,3})(?:[.)]|$)/;

/** The room that a document leaves for an answer, such as `Jawab: ......`. */
const ROOM = /^[\s.\u2026_]*$/;

/** What says that something is of several questions, such as `soal 6-8`. */
const SHARED =
  /\b(?:soal|nomor|no\.?|questions?)\s+(?:(?:nomor|no\.?)\s*)?\d{1,3}\s*(?:[-\u2013\u2014]|s\/?d|sampai(?:\s+dengan)?|hingga|dan|to|and)\s*\d{1,3}\b/i;

/** A line of a tick or a cross alone, as before the first option. */
const TICKED = new RegExp(
  String.raw`^(?:[${TICKS}${CROSSES}\u221avx]|\[[${TICKS}${CROSSES}vx]\])$`,
  "iu",
);

/**
 * An option that a tick or a cross stands beside, which marks it, or the one
 * that follows. An option may be such a sign itself, or end in a letter.
 */
const BESIDE_TICK = new RegExp(
  String.raw`^(?=.*[\p{L}\p{N}])(?:[${TICKS}${CROSSES}]\s|.*(?:\t[${TICKS}${CROSSES}\u221a]|(?:[${TICKS}${CROSSES}\u221a]|\t[vx]|\s\[[${TICKS}${CROSSES}vx]\])$))`,
  "isu",
);

export interface Written {
  /** The number before it, if it has one. */
  readonly number?: number | undefined;
  /** The lines of its text. */
  readonly text: readonly string[];
  readonly options?:
    Pick<Options, "texts" | "isSmall" | "areUnseen"> | undefined;
  /** The table of statements in the place of options. */
  readonly table?: StatementTable | undefined;
  /** What each line of its answer states, or the lines of a model answer. */
  readonly answers: readonly string[];
  /** The lines of its explanation, if it has one. */
  readonly explanation?: readonly string[];
}

/** Whether `written` is answered by choosing, among options or columns. */
export function isChosen({ options, table }: Written): boolean {
  return options !== undefined || table !== undefined;
}

/** The block of `lines` that are no question. */
export function unreadOf(
  lines: readonly string[],
): Extract<Block, { kind: "unread" }> {
  const words = lines.join(" ").trim().split(/\s+/);
  const start = words.slice(0, START_WORDS).join(" ");
  return {
    kind: "unread",
    start: words.length > START_WORDS ? `${start} \u2026` : start,
  };
}

/**
 * Whether what is written so is an essay: it has nothing to choose from, and a
 * model answer or an explanation. One whose answer is a letter, or the number
 * of a line in its text, has options that are not read; one that only judges
 * has statements that are not; and one that states an answer in its text is of
 * a list of answers.
 */
function isWrittenAsEssay(written: Written): boolean {
  const { text, answers, explanation = [] } = written;
  const [first = ""] = answers;
  const [, number] = NUMBER_FIRST.exec(first) ?? [];
  return (
    !isChosen(written) &&
    !isEmptyText([...answers, ...explanation].join("")) &&
    !isStated(first) &&
    !ANSWER.test(first) &&
    !JUDGEMENTS.test(answers.join("\n")) &&
    (number === undefined ||
      text.every((line) => NUMBERED.exec(line)?.[1] !== number)) &&
    !text
      .map((line) => line.replace(NUMBERED, ""))
      .some((line) => ANSWER.test(line) || isStated(line))
  );
}

/** What the answers of a question state together. */
interface Answered extends Pick<PlainQuestion, "right" | "judged"> {
  /** What they state, where that leaves open which is right, or else empty. */
  readonly unclear: string;
  /** The letter that they state, where none repeats the option behind it. */
  readonly letter?: string | undefined;
  /** What each says beside that. */
  readonly reasons: readonly string[];
}

/** What `answers` state of `options`. */
function chosenIn(
  answers: readonly string[],
  options: PlainQuestion["options"],
): Answered {
  const said = answers.map((answer) => saidOf(answer, options));
  const stated = [...new Set(said.map((each) => each.stated))];
  const named = stated.length === 1 ? (stated[0] ?? "").split(", ") : [];
  const isKnown =
    new Set(named).size === named.length &&
    named.every((letter) => options.some(({ id }) => id === letter));
  const right = isKnown ? named : [];
  const isAlone = said.every(
    ({ reason }, index) =>
      reason !== "" || ALL_LETTERS.test(answers[index] ?? ""),
  );
  return {
    right,
    letter: isAlone && stated.join(OR).length === 1 ? stated[0] : undefined,
    unclear: right.length === 0 ? stated.join(OR) : "",
    reasons: said.map(({ reason }) => reason),
  };
}

/** What `answers` and the ticks of `table` state of its statements. */
function judgedIn(
  answers: readonly string[],
  table: StatementTable,
  leftOut: Set<LeftOut>,
): Answered {
  const said = answers.map((answer) => judgedBy(answer, table));
  const rights = rightsOf(table, said);
  const columns = table.columns.map((column, index) => ({
    id: identifierAt(index),
    text: unmarked(column, leftOut),
  }));
  return {
    right: [],
    judged: {
      columns,
      statements: table.statements.map((statement, index) => ({
        id: identifierAt(columns.length + index),
        text: unmarked(statement.text, leftOut),
        right: columns[rights[index] ?? NaN]?.id,
      })),
    },
    unclear: rights.includes(undefined) ? answers.join(OR) : "",
    reasons: said.map((each) => each?.reason ?? ""),
  };
}

/**
 * The block that is written so. What its answer says behind the letters is of
 * the explanation, unless it repeats the option.
 */
export function blockOf(written: Written): Block {
  const { number, options, table } = written;
  const { text: lines, explanation = [] } = written;
  const answers = written.answers.filter((answer) => !ROOM.test(answer));
  const guide = isWrittenAsEssay(written) ? answers : undefined;
  const leftOut = new Set<LeftOut>(options?.areUnseen ? ["marked"] : []);
  const points = pointsIn(answers.join(", "));
  const paragraphs = (each: readonly string[]) =>
    each
      .map((line) => unmarked(line, leftOut))
      .filter((line) => line !== "")
      .join("\n");
  const text = paragraphs(lines);
  const texts = (options?.texts ?? []).map((option, index) => ({
    id: letterOf(index),
    text: unmarked(option, leftOut),
    points: points.get(letterOf(index)),
  }));
  const said = guide === undefined ? answers : [];
  const { unclear, letter, reasons, ...answered } =
    table === undefined
      ? chosenIn(said, texts)
      : judgedIn(said, table, leftOut);
  const { columns = [], statements = [] } = answered.judged ?? {};
  const judged = [...columns, ...statements].map((line) => line.text);
  if (
    isEmptyText(text) ||
    table?.isWhole === false ||
    options?.texts.some((option) => BESIDE_TICK.test(option)) === true ||
    (isChosen(written) && lines.some((line) => TICKED.test(line.trim()))) ||
    (texts.length < 2 && table === undefined && guide === undefined) ||
    (number === undefined && isChosen(written) && SHARED.test(text)) ||
    Math.max(texts.length, statements.length) > MAX_OPTIONS ||
    [...texts.map((option) => option.text), ...judged].some(isEmptyText)
  ) {
    return unreadOf([
      ...lines,
      ...(options?.texts ?? []),
      ...judged,
      ...answers,
      ...explanation,
    ]);
  }
  const given = texts.filter((option) => option.points !== undefined);
  const areClear = points.size > 0 && points.size === given.length;
  const guided = paragraphs(guide ?? []);
  const explained = paragraphs([...reasons, ...explanation]);
  return {
    kind: "question",
    number,
    question: {
      text,
      options: texts,
      labels: options?.areUnseen
        ? "none"
        : options?.isSmall
          ? "small_letters"
          : "capital_letters",
      ...answered,
      ...(guided && { guide: guided }),
      ...(explained && { explanation: explained }),
    },
    ...(!areClear && unclear !== "" && { unclear }),
    letter,
    leftOut: [...leftOut],
  };
}
