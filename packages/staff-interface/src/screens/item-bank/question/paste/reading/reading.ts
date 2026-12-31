/**
 * The questions that a text holds, written as teachers write them in a
 * document: a text with an optional number, options that begin with a letter,
 * a line with the letters of the right ones, or with each letter and its
 * points, and before or after that line an explanation; or a table of
 * statements in place of the options; or without either and with a model
 * answer or an explanation, as an essay; or with the answers of all behind
 * them, each by the number of its question; or the rows of a spreadsheet.
 * Each picture stands in it as a mark with its number.
 */
import { wholeText } from "../../words.ts";
import { readMarks, settled } from "../marked.ts";
import { lettersOf, PICTURE } from "../plain-question.ts";
import {
  ALL_LETTERS,
  behindOptions,
  EXPLANATION,
  isStated,
  JUDGEMENTS,
  saidIn,
  STATED,
} from "./answers.ts";
import {
  beginsNext,
  closes,
  closingOptions,
  endsExplanation,
  nextOf,
  type Reading,
} from "./beginnings.ts";
import { type Block, blockOf, isChosen, unreadOf } from "./blocks.ts";
import { withoutInitials } from "./initials.ts";
import { headsAnswers, type Keys, nameOf, partOf } from "./keys.ts";
import { isExplanation, type Line, lineOf, linesOf } from "./lines.ts";
import { readLooked } from "./looks.ts";
import { LOST_PICTURE } from "./marks.ts";
import { asksToMatch, type Part, placeIn, sharedOut } from "./matching.ts";
import { CROSSES, FIRST_OPTION, LETTERED, TICKS } from "./options.ts";
import { type PartsOf, withParts } from "./parts.ts";
import { blocksOfRows, isWholeQuestion, onLines, rowsOf } from "./rows.ts";
import {
  isJudging,
  isTicked,
  judgedBy,
  namesColumn,
  type StatementTable,
} from "./statement-table.ts";
import { tablesIn } from "./table-rows.ts";

/** The most blocks of a text that are read. */
export const MAX_BLOCKS = 200;

/** What ends a line of a text, each program having its own. */
const LINE_ENDS = /\r\n?|[\v\f\u0085\u2028\u2029]/g;

/** What makes a picture of the tick or the cross before it. */
const PICTURED = new RegExp(`(?<=[${TICKS}${CROSSES}])\\ufe0f`, "gu");

/** Whether `line` says what it is, and is more than a line of a text. */
function isSpeaking(line: Line): boolean {
  const { number, answer, keyed, options, table, words } = line;
  return (
    [number, answer, keyed, options, table].some(
      (each) => each !== undefined,
    ) ||
    isExplanation(line) ||
    headsAnswers(words)
  );
}

/** The block that `line` begins. */
function begun({ words, number, rest, options, table }: Line): Reading {
  const isText = options === undefined && table === undefined;
  return {
    number,
    text: isText ? [number === undefined ? words : rest] : [],
    options,
    table,
    answers: [],
    step: number === undefined || !isText ? undefined : lineOf(rest).counted,
    hasUnread: FIRST_OPTION.test(words),
  };
}

/**
 * The keys that begin at `index` of `lines`, where they end, the lines above
 * them, and the part that the last of these names: two or more, and before them
 * the lines of their headings. What stands before the options of a question is
 * of its text.
 */
function keysAt(
  lines: readonly Line[],
  index: number,
):
  | (Keys & {
      readonly end: number;
      readonly part: string | undefined;
      readonly titles: readonly string[];
    })
  | undefined {
  const { words = "", keyed, answer = "" } = lines[index] ?? {};
  if (keyed === undefined && (answer !== "" || !headsAnswers(words))) {
    return undefined;
  }
  let end = keyed === undefined ? nextOf(lines, index + 1, isSpeaking) : index;
  const { words: below = "", keyed: under } = lines[end] ?? {};
  if (under === undefined && headsAnswers(below)) {
    // The headings of a table stand beneath the heading of the keys.
    end = nextOf(lines, end + 1, isSpeaking);
  }
  const part = partOf(lines[end - 1]?.words ?? "");
  const heading = keyed?.heading ?? words;
  const titles = [
    heading,
    ...lines.slice(index, end).map((line) => line.words),
  ];
  const given = [];
  for (let line = lines[end]; line?.keyed; line = lines[end]) {
    given.push(line.keyed.keys);
    end += 1;
  }
  const keys = given.flat();
  if (keys.length < 2) {
    return undefined;
  }
  const next = nextOf(
    lines,
    end,
    ({ number, options }) => number !== undefined || options !== undefined,
  );
  return lines[next]?.options === undefined
    ? { heading, keys, end, part, titles }
    : undefined;
}

/**
 * What the lines from the one at `index` state of `table`, and where that
 * ends: the line of its answer, or a line for each statement, also beneath a
 * heading. Where keys go on behind them, they are all of questions.
 */
function judgedAt(
  lines: readonly Line[],
  index: number,
  table: StatementTable,
): { readonly answer: string; readonly end: number } | undefined {
  const { words = "", answer } = lines[index] ?? {};
  const isHeaded =
    answer === "" || (answer === undefined && headsAnswers(words));
  const isNamed = isHeaded || answer !== undefined;
  const given: string[] = [];
  let read: { readonly answer: string; readonly end: number } | undefined;
  let next = isHeaded ? index + 1 : index;
  for (let line = lines[next]; line !== undefined; line = lines[next]) {
    const said = line.answer ?? line.words;
    if (
      (given.length > 0 && line.answer !== undefined) ||
      !isJudging(said, table)
    ) {
      break;
    }
    next += 1;
    given.push(said);
    const whole = given.join("\n");
    const judged = judgedBy(whole, table);
    if (judged !== undefined && (isNamed || judged.reason === undefined)) {
      read = { answer: whole, end: next };
    }
    if (
      given.length === table.statements.length ||
      judged?.columns.filter(({ length }) => length > 0).length ===
        table.statements.length
    ) {
      break;
    }
  }
  const goesOn = read !== undefined && lines[read.end]?.keyed?.heading === "";
  return goesOn ? undefined : read;
}

/**
 * Whether the table `table`, the line `index` of `lines`, is what an essay asks
 * about. Behind one that has its answers already stand other words that ask,
 * whose answer does not judge; and behind one to fill in, whose first heading
 * speaks of no statements, an answer that names none of its columns.
 */
function isAskedAbout(
  lines: readonly Line[],
  index: number,
  table: StatementTable,
): boolean {
  const next = nextOf(lines, index + 1, isSpeaking);
  const { [index + 1]: behind, [next]: closing, [next + 1]: below } = lines;
  if (closing?.keyed !== undefined) {
    return false;
  }
  const areAnswered = isTicked(table) && next > index + 1;
  const answer = closing?.answer === "" ? below?.words : closing?.answer;
  if (answer !== undefined) {
    return (
      !ALL_LETTERS.test(answer) &&
      !JUDGEMENTS.test(answer) &&
      (areAnswered || (table.about !== "" && !namesColumn(answer, table)))
    );
  }
  return (
    areAnswered &&
    closing?.table === undefined &&
    behind?.letter === undefined &&
    behind?.followsBlank === false &&
    /[.!?:\u2026]$/.test(behind.words)
  );
}

/**
 * Whether `table`, the line `index` of `lines`, has statements to judge: its
 * answers follow, or neither options nor an essay that asks about it.
 */
function isJudgedTable(
  lines: readonly Line[],
  index: number,
  table: StatementTable,
): boolean {
  const next = nextOf(lines, index + 1, isSpeaking);
  return (
    judgedAt(lines, next, table) !== undefined ||
    (closingOptions(lines, index) === undefined &&
      !isAskedAbout(lines, index, table))
  );
}

/**
 * Whether the options in the line `index` of `lines` are a list in the text of
 * a question, whose own follow with capital letters.
 */
function isList(lines: readonly Line[], index: number): boolean {
  const next = nextOf(lines, index + 1, isSpeaking);
  return (
    lines[index]?.options?.isSmall === true &&
    lines[next]?.options?.isSmall === false
  );
}

/** Whether an answer or an explanation at `index` would be of `current`. */
function isOpenAt(
  lines: readonly Line[],
  index: number,
  current: Reading,
): boolean {
  return isChosen(current)
    ? current.explanation === undefined
    : (lines[index]?.answer !== undefined && current.ending !== undefined) ||
        closes(lines, index);
}

/**
 * Whether `answer`, which stands behind the last of `questions`, has a letter
 * for each of them, and none has another answer: it may be of all.
 */
function isOfAll(answer: string, questions: readonly Reading[]): boolean {
  return (
    questions.length > 1 &&
    questions.every(({ answers }) => answers.length === 0) &&
    ALL_LETTERS.test(answer) &&
    answer.match(/(?<!\p{L})\p{L}(?!\p{L})/gu)?.length === questions.length
  );
}

/** Takes `line` as one of the explanation or the model answer of `current`. */
function explain(current: Reading, { words, counted, answer }: Line): void {
  if (current.answers.length === 0 && answer !== undefined) {
    const { table } = current;
    if (table !== undefined && judgedBy(answer, table) !== undefined) {
      current.answers.push(answer);
      return;
    }
    const { stated } = saidIn(answer);
    if (STATED.test(stated)) {
      current.answers.push(stated);
      if (STATED.test(answer)) {
        return;
      }
    }
  }
  current.step = counted ?? current.step;
  current.ending?.push(words);
}

/**
 * Whether `keys` are of the statements that the text of `current` counts, and
 * of no question before it: they are as many, and the line `below` them does
 * not head that text again, whose own answers would follow it.
 */
function areOfText(
  keys: Keys["keys"],
  current: Reading | undefined,
  below: string,
): boolean {
  return (
    current !== undefined &&
    !isChosen(current) &&
    current.ending === undefined &&
    current.step === keys.length &&
    !current.text.some((line) => nameOf(line) === nameOf(below))
  );
}

/** Whether `current` is only a heading, which was one of those `headed`. */
function headsAgain(
  current: Reading | undefined,
  headed: readonly string[],
): boolean {
  const [title = "", ...others] = current?.text ?? [];
  return others.length === 0 && headed.includes(nameOf(title));
}

/** Those of `questions` in `part`, if it is one of those that are `headed`. */
function questionsIn(
  part: string | undefined,
  questions: readonly Reading[],
  headed: readonly string[],
): readonly Reading[] | undefined {
  return part !== undefined && headed.includes(part)
    ? questions.filter((question) => question.part === part)
    : undefined;
}

/**
 * Takes each of `keys` as the answer of the one of `questions` with its number,
 * and returns the others. One that is of none of them, of two, or of one whose
 * options are not read, is not matched by its place, since that is of another
 * question where one was not read.
 */
function answerBy(
  keys: Keys["keys"],
  questions: readonly Reading[],
): Keys["keys"] {
  return keys.filter(({ number, stated }) => {
    const [question, ...others] = questions.filter(
      (each) => each.number === number,
    );
    if (question === undefined || others.length > 0 || !isChosen(question)) {
      return true;
    }
    question.answers.push(stated);
    return false;
  });
}

/**
 * The keys at `index` of `lines` if one of them has the number of one of
 * `questions` without an answer, so that they may be of these.
 */
function sharedKeys(
  lines: readonly Line[],
  index: number,
  questions: readonly Reading[],
): ReturnType<typeof keysAt> {
  const keyed = keysAt(lines, index);
  const isOpen = ({ answers, table }: Reading) =>
    answers.length === 0 && !(table !== undefined && isTicked(table));
  return keyed?.keys.some(({ number }) =>
    questions.some((each) => each.number === number && isOpen(each)),
  ) === true
    ? keyed
    : undefined;
}

/** The blocks of `text`, written in lines. */
function blocksOfLines(text: string, parts: PartsOf): readonly Block[] {
  const lines = linesOf(text, parts);
  const read: (Reading | Block)[] = [];
  let reading: Reading | undefined;
  /** The number of the last question that had one. */
  let last: number | undefined;
  /** The questions whose keys may follow, and whether some have. */
  let asked: Reading[] = [];
  let areKeyed = false;
  /** The names of the parts of the text, the last of which goes on. */
  const headed: string[] = [];
  let part: Part = { heading: [] };
  /** Ends what is read, which is said nowhere if it `headsKeys`. */
  const end = (headsKeys = false) => {
    if (reading !== undefined && !headsKeys) {
      const { number, hasUnread = false } = reading;
      read.push(reading);
      part = placeIn(part, reading);
      if (
        isChosen(reading) ||
        reading.items !== undefined ||
        (number !== undefined && hasUnread)
      ) {
        asked = areKeyed ? [] : asked;
        reading.part = headed.at(-1);
        asked.push(reading);
        areKeyed = false;
      } else if (number === undefined) {
        headed.push(...reading.text.flatMap((line) => partOf(line) ?? []));
      }
    }
    reading = undefined;
  };
  /** Where the lines begin that are not yet read. */
  let from = 0;
  for (const [index, line] of lines.entries()) {
    if (index < from) {
      continue;
    }
    const { words, number, options, table } = line;
    if (
      table !== undefined &&
      reading?.ending === undefined &&
      isJudgedTable(lines, index, table)
    ) {
      const about = lineOf(table.about);
      if (
        reading === undefined ||
        about.number !== undefined ||
        beginsNext(lines, index, reading, last)
      ) {
        end();
        reading = { ...begun(line), number: about.number };
        last = about.number ?? last;
      }
      reading.table = table;
      const [asked, said] = [reading.text.join(" "), about.rest].map((words) =>
        lettersOf(words).toLowerCase(),
      );
      if (!asked?.includes(said ?? "")) {
        reading.text.push(about.rest);
      }
      // What stands between it and its answers is of the question too.
      const next = nextOf(lines, index + 1, isSpeaking);
      if (judgedAt(lines, next, table) !== undefined) {
        const between = lines.slice(index + 1, next);
        reading.text.push(...between.map((each) => each.words));
        from = next;
      }
      continue;
    }
    const judged =
      reading?.table !== undefined &&
      reading.explanation === undefined &&
      reading.answers.length === 0
        ? judgedAt(lines, index, reading.table)
        : undefined;
    if (reading?.table !== undefined && judged !== undefined) {
      const shared = areKeyed ? undefined : sharedKeys(lines, index, asked);
      if (shared === undefined) {
        reading.answers.push(judged.answer);
        from = judged.end;
        continue;
      }
      if (!isTicked(reading.table)) {
        const { heading, keys } = shared;
        end();
        read.push(unreadOf([heading, ...keys.map((key) => key.words)]));
        from = shared.end;
        continue;
      }
    }
    const isOpen = reading !== undefined && isOpenAt(lines, index, reading);
    const isOption =
      options !== undefined &&
      reading?.answers.length === 0 &&
      reading.ending === undefined &&
      !isChosen(reading) &&
      !isList(lines, index);
    // Behind keys, a line without a number heads another part.
    const isBetween = areKeyed && reading?.number === undefined;
    const keyed =
      !isOption && (line.keyed?.heading !== "" || isOpen || isBetween)
        ? keysAt(lines, index)
        : undefined;
    if (keyed !== undefined) {
      const { heading, keys } = keyed;
      const current = reading;
      const isTitle = headsAgain(current, headed);
      end(isTitle);
      const above =
        current?.number === undefined &&
        current?.options === undefined &&
        current?.items === undefined
          ? (current?.text ?? [])
          : [];
      const titles = [...above, ...keyed.titles];
      const isMixed = asksToMatch(titles) || asked.some((each) => each.items);
      const own = questionsIn(keyed.part, asked, headed);
      const { [keyed.end]: { words: below } = { words: "" } } = lines;
      const isToMatch =
        current?.items !== undefined && current.number === undefined;
      const isNamed = own !== undefined || isToMatch;
      const isOfText = areOfText(keys, isNamed ? undefined : current, below);
      areKeyed ||= !isOfText;
      const behind = isOfText ? [] : asked;
      const { of, counted, others } = isMixed
        ? sharedOut(keys, titles, behind)
        : { of: own ?? behind, counted: keys, others: [] };
      const left = [...answerBy(counted, of), ...others];
      if (left.length > 0) {
        const title = isTitle ? (current?.text ?? []) : [heading];
        read.push(unreadOf([...title, ...left.map((key) => key.words)]));
      }
      from = keyed.end;
      continue;
    }
    const answer =
      line.answer ??
      (reading?.options === undefined ? undefined : behindOptions(words));
    const named =
      isOpen && reading?.explanation === undefined
        ? EXPLANATION.exec(words)
        : null;
    if (
      reading !== undefined &&
      isOpen &&
      answer !== undefined &&
      (isChosen(reading) || reading.answers.length === 0)
    ) {
      const open = [...(areKeyed ? [] : asked), reading];
      reading.answers.push(isOfAll(answer, open) ? words : answer);
      if (!isChosen(reading) && !isStated(answer)) {
        reading.ending = reading.answers;
        reading.step = undefined;
      }
    } else if (
      reading !== undefined &&
      named !== null &&
      (named[1] !== undefined ||
        (/^\p{Lu}/u.test(words) && !endsExplanation(lines, index, reading)))
    ) {
      reading.ending = reading.explanation = [];
      reading.step = undefined;
      const explained = words.slice(named[0].length);
      if (explained !== "") {
        explain(reading, lineOf(explained));
      }
    } else if (reading !== undefined && isOption) {
      reading.options = options;
    } else if (
      reading === undefined ||
      beginsNext(lines, index, reading, last)
    ) {
      end();
      reading = begun(line);
      last = number ?? last;
    } else if (reading.ending !== undefined) {
      explain(reading, line);
    } else {
      const isUnread = FIRST_OPTION.test(words);
      reading.hasUnread ||= isUnread;
      reading.step = isUnread ? undefined : (line.counted ?? reading.step);
      reading.text.push(words);
    }
  }
  end();
  // The title of a question before its number says nothing itself.
  return read
    .map((each) =>
      "kind" in each
        ? each
        : each.items === undefined
          ? blockOf(each)
          : unreadOf([...each.text, ...(each.options?.texts ?? [])]),
    )
    .filter((block) => block.kind === "question" || block.start !== "");
}

/**
 * Whether each of `rows` is a question, and not a line of one, as an option or
 * a statement is. A letter before cells that say something else is an initial,
 * and what stands beneath a row with options or an answer is no table of it.
 */
function areQuestions(rows: readonly (readonly string[])[]): boolean {
  const [heads = []] = rows;
  return (
    rows.every(
      (row) =>
        row.length > 3 &&
        (!LETTERED.test(row[0] ?? "") ||
          row.some((cell) => cell !== "" && !LETTERED.test(cell))),
    ) &&
    [...tablesIn(rows).keys()].every((at) =>
      isWholeQuestion(heads, rows[at - 1]),
    )
  );
}

/**
 * The blocks of `text`, which has no marks of looks, in their order; `parts`
 * are the marked words of its sentences.
 */
function blocksOfText(text: string, parts: PartsOf): readonly Block[] {
  const rows = rowsOf(text);
  return withoutInitials(
    (areQuestions(rows) ? blocksOfRows(rows) : undefined) ??
      blocksOfLines(onLines(text), parts),
  );
}

/**
 * The blocks of `pasted`, in their order. A picture whose number `isHeld`
 * does not know was left out.
 */
export function blocksOf(
  pasted: string,
  isHeld: (number: string) => boolean = () => false,
): readonly Block[] {
  const text = wholeText(
    pasted.replaceAll(LINE_ENDS, "\n").replaceAll(PICTURED, ""),
  ).replaceAll(PICTURE, (mark, number: string) =>
    isHeld(number) ? mark : LOST_PICTURE,
  );
  const { marked, parts } = withParts(settled(readMarks(text)));
  return readLooked(marked, (words) => blocksOfText(words, parts));
}
