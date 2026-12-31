/**
 * The right answers of the questions found, as a key has them, for the author
 * to compare with a key of their own: an answer that was read wrongly of an
 * unusual text shows there, before anything is saved.
 */
import type { ReactNode } from "react";

import { useLanguage, useStrings } from "../../../../locales/localization.tsx";
import { questionStrings } from "../../../../locales/part-strings.ts";
import type { Found } from "./found.tsx";
import { wordsOf } from "./marked.ts";
import { isEssay } from "./plain-question.ts";

/** The most characters that the columns of statements take, one by one. */
const MAX_COLUMNS = 40;

/** What says the right answer of a question in the words of a key. */
function useRightOf(): (found: Found) => string {
  const { questionKinds } = useStrings().content;
  const { paste: words } = questionStrings.useStrings();
  const list = new Intl.ListFormat(useLanguage());
  return ({ question, block, points }) => {
    const { options, right, judged } = question;
    if (points === undefined) {
      return options
        .filter((option) => option.points !== undefined)
        .map(({ id, points: given = "" }) => id + given)
        .join(" ");
    }
    if (isEssay(question)) {
      return questionKinds.essay.toLowerCase();
    }
    const open = block.unclear === undefined ? words.none : words.notClear;
    if (judged === undefined) {
      return right.length === 0 ? open : list.format(right);
    }
    const { columns, statements } = judged;
    const rights = statements
      .map((statement) => columns.find(({ id }) => id === statement.right))
      .map((column) => (column === undefined ? open : wordsOf(column.text)))
      .join(", ");
    return rights.length > MAX_COLUMNS
      ? `(${words.statements(statements.length)})`
      : `(${rights})`;
  };
}

/**
 * The right answers of `found` in one sentence, each behind the number that its
 * question has in the text, or behind its place where not each has one.
 */
export function RightAnswers({
  found,
}: {
  readonly found: readonly Found[];
}): ReactNode {
  const { paste: words } = questionStrings.useStrings();
  const rightOf = useRightOf();
  const written = found.flatMap(({ block: { number = [] } }) => number);
  const numbers =
    written.length === found.length
      ? written
      : found.map(({ number }) => number);
  const answers = found.map((each, index) => {
    const { [index]: number = 0, [index - 1]: before } = numbers;
    const goesOn = before === undefined || number > before;
    const parted = before === undefined ? "" : goesOn ? ", " : "; ";
    return `${parted}${String(number)}\u00a0${rightOf(each)}`;
  });
  return <p>{words.rightAnswers(answers.join(""))}</p>;
}
