/**
 * Where a question begins in the lines of a text. The text of a question, its
 * model answer, and its explanation may count lines themselves, so the number
 * of a line alone says little: what follows it shows whose it is.
 */
import { EXPLANATION, isStated, NAME_ALONE } from "./answers.ts";
import { isChosen, type Written } from "./blocks.ts";
import { isExplanation, type Line } from "./lines.ts";
import { FIRST_OPTION, type Options } from "./options.ts";
import type { StatementTable } from "./statement-table.ts";

/** A block as it is being read. */
export interface Reading extends Written {
  text: string[];
  options?: Options | undefined;
  table?: StatementTable | undefined;
  readonly answers: string[];
  explanation?: string[];
  /** The model answer or the explanation, whichever its last lines are of. */
  ending?: string[];
  /** The last number before a line of those, or else of its text. */
  step?: number | undefined;
  /** Whether options begin in its text, which are not read. */
  hasUnread?: boolean;
  /** Whether it is of a part that asks to match, and no question. */
  isToMatch?: boolean;
}

/** Where the first of `lines` from the one at `index` is that `isIt`, if any. */
export function nextOf(
  lines: readonly Line[],
  index: number,
  isIt: (line: Line) => boolean,
): number {
  let next = index;
  for (let line = lines[next]; line && !isIt(line); line = lines[next]) {
    next += 1;
  }
  return next;
}

/**
 * What closes the options that stand after the line `index` of `lines` as
 * those of a question do: the line of an answer, an explanation, or neither;
 * or `undefined` where none stand there. Statements counted from 1 may stand
 * before them, and after a table no other.
 */
export function closingOptions(
  lines: readonly Line[],
  index: number,
): "answer" | "explanation" | "neither" | undefined {
  const isTable = lines[index]?.table !== undefined;
  let statements = 0;
  let next = index + 1;
  for (
    let line = lines[next];
    line?.options === undefined;
    line = lines[next]
  ) {
    const { words = "", number, counted, answer, table } = line ?? {};
    // A line with the name of an answer alone may head the options.
    if (
      line === undefined ||
      (isTable && table !== undefined) ||
      (answer === undefined ? EXPLANATION.test(words) : answer !== "") ||
      (number !== undefined && number !== statements + 1)
    ) {
      return undefined;
    }
    statements = counted ?? statements;
    next += 1;
  }
  const closing = lines[next + 1];
  // A number that stands alone behind a table is that of the next question.
  return isTable && statements === 1
    ? undefined
    : closing?.answer !== undefined
      ? "answer"
      : closing !== undefined && EXPLANATION.test(closing.words)
        ? "explanation"
        : "neither";
}

/**
 * Whether the line `index` of `lines` gives the answer or the explanation of a
 * question whose options have not been read. What only sounds like the name of
 * an answer is of its text where they follow, such as "Jawaban yang benar:".
 */
export function closes(lines: readonly Line[], index: number): boolean {
  const line = lines[index];
  return line?.answer === undefined
    ? line !== undefined && isExplanation(line)
    : NAME_ALONE.test(line.words) || closingOptions(lines, index) === undefined;
}

/**
 * The line that shows the line `index` of `lines` to begin a question without
 * options, if it does: a table of statements, a model answer, or an
 * explanation, before which stand no option and no number but those of
 * statements counted from 1.
 */
function closingAt(lines: readonly Line[], index: number): Line | undefined {
  let statements = 0;
  let next = index + 1;
  for (let line = lines[next]; line !== undefined; line = lines[next]) {
    if (line.table !== undefined) {
      return line;
    }
    if (closes(lines, next)) {
      return isStated(line.answer ?? "") ? undefined : line;
    }
    if (line.number === statements + 1) {
      statements = line.counted ?? statements;
    } else if (line.number !== undefined || line.options !== undefined) {
      return undefined;
    }
    next += 1;
  }
  return undefined;
}

/**
 * Whether the line `index` of `lines`, with the number 1, begins a question and
 * no list in the text before it, which `isNumbered` if it is of a question
 * with a number: the options follow before the number 2, or the count goes on
 * behind them.
 */
function countsQuestions(
  lines: readonly Line[],
  index: number,
  isNumbered: boolean,
): boolean {
  const { words = "" } = lines[index] ?? {};
  if (FIRST_OPTION.test(words)) {
    return true;
  }
  if (/\s\(?2[.)]/.test(words)) {
    return false;
  }
  const isCounted = ({ number, words }: Line) =>
    number !== undefined || FIRST_OPTION.test(words);
  let count = 1;
  let next = nextOf(lines, index + 1, isCounted);
  while (lines[next]?.number === count + 1) {
    count += 1;
    next = nextOf(lines, next + 1, isCounted);
  }
  if (!FIRST_OPTION.test(lines[next]?.words ?? "")) {
    return !isNumbered && count === 1 && next < lines.length;
  }
  const following = nextOf(
    lines,
    next + 1,
    (line) => line.number !== undefined,
  );
  return count === 1 || (!isNumbered && lines[following]?.number === count + 1);
}

/**
 * Whether the line `index` of `lines` ends the explanation or the model answer
 * of `current` as another question. What stands there may itself be counted,
 * or go through the options by their letters. So a question that has a number,
 * or stands behind the one with the number `last`, is followed by the next
 * number, but for a step of the explanation; by another, only where options,
 * an answer, or an explanation of its own show it to be a question, and no
 * step. One without a number is followed by what stands after an empty line,
 * but for the line of its answer, or by the line before the next options or
 * before a table.
 */
export function endsExplanation(
  lines: readonly Line[],
  index: number,
  current: Reading,
  last: number | undefined,
): boolean {
  const { [index]: line, [index + 1]: following } = lines;
  const { number, letter, answer, options, followsBlank = false } = line ?? {};
  if (letter !== undefined || options !== undefined) {
    return false;
  }
  const isAnswered = !isChosen(current) || current.answers.length > 0;
  const isOwn = () => {
    const closed = closingOptions(lines, index);
    return closed === "explanation" || (closed === "answer" && isAnswered);
  };
  if (number === undefined) {
    return (
      current.number === undefined &&
      ((followsBlank &&
        answer === undefined &&
        current.ending !== undefined &&
        current.ending.length > 0) ||
        following?.table !== undefined ||
        (following?.options !== undefined && isOwn()))
    );
  }
  const isShown = () => {
    const closing = isAnswered ? closingAt(lines, index) : undefined;
    if (
      closing === undefined ||
      closing.table !== undefined ||
      closing.answer !== undefined ||
      current.explanation !== undefined
    ) {
      return closing !== undefined;
    }
    // The line may be the last of a list in the model answer, and the
    // explanation that of `current`: the number after it is the same then.
    const next = nextOf(lines, index + 1, (each) => each.number !== undefined);
    return next < lines.length && lines[next]?.number !== number;
  };
  const own = current.number ?? last;
  const hasOptions = closingOptions(lines, index) !== undefined;
  if (number === (own ?? NaN) + 1) {
    return current.step !== own || hasOptions || isShown();
  }
  const isStep = number === (current.step ?? NaN) + 1;
  // Its name or a colon announces the steps of an explanation.
  const isFirstStep =
    number === 1 && /(?:^|:)$/.test(current.ending?.at(-1) ?? "");
  return isOwn() || (!isStep && ((hasOptions && !isFirstStep) || isShown()));
}

/**
 * Whether the line `index` of `lines` begins another question after `current`.
 * The last question that had a number had `last`.
 */
export function beginsNext(
  lines: readonly Line[],
  index: number,
  current: Reading,
  last: number | undefined,
): boolean {
  const { number, followsBlank = false } = lines[index] ?? {};
  if (current.ending !== undefined) {
    return endsExplanation(lines, index, current, last);
  }
  if (current.answers.length > 0 || isChosen(current)) {
    return true;
  }
  if (number === undefined || number === (current.step ?? NaN) + 1) {
    return false;
  }
  // The text of a question may count lines, from 1 on, before its options.
  const isNumbered = current.number !== undefined && current.hasUnread !== true;
  return (
    (number > (current.number ?? 0) && followsBlank) ||
    number === (last ?? NaN) + 1 ||
    (number === 1
      ? countsQuestions(lines, index, isNumbered)
      : !isNumbered || number === current.number) ||
    closingAt(lines, index) !== undefined
  );
}
