/** The answers of a text that stand above their questions. */
import { behindOptions, statesAnswer } from "./answers.ts";
import type { Line } from "./lines.ts";

/** What `line` states as the answer of one question. */
function answerOf({ words, answer }: Line): string | undefined {
  return answer ?? behindOptions(words);
}

/**
 * Whether the answers in `lines`, or the keys of its parts, stand above their
 * questions: before the first stands one, and behind the last none. Each would
 * be read as that of the question before its own.
 */
export function areAbove(lines: readonly Line[]): boolean {
  const isAsking = ({ number, options, table, keyed }: Line) =>
    keyed === undefined &&
    [number, options, table].some((each) => each !== undefined);
  // A letter alone may be the title of a part.
  return (
    lines
      .slice(0, Math.max(lines.findIndex(isAsking), 0))
      .some(
        (line) =>
          line.keyed !== undefined ||
          (line.words.length > 1 && statesAnswer(answerOf(line) ?? "")),
      ) &&
    !lines
      .slice(lines.findLastIndex(isAsking) + 1)
      .some((line) => line.keyed !== undefined || answerOf(line) !== undefined)
  );
}

/** `line` of a text whose answers stand above, which is then no answer. */
export function withoutAnswer(line: Line): Line {
  return line.keyed !== undefined || answerOf(line) === undefined
    ? line
    : { ...line, answer: undefined, isAbove: true };
}
