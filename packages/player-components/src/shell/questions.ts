import type {
  AvailableMoves,
  ItemKey,
  ItemView,
} from "@provatia/kernel-client";

import type { QuestionNumbers, Strings } from "../locales/locale.js";

/** An item as the questions of the test it stands for. */
export interface ItemQuestions extends QuestionNumbers {
  readonly item: ItemKey;
  /** Its title, where it stands for none, and so has no number. */
  readonly title?: string;
  /** How many of them are answered. */
  readonly answered: number;
  /** How many of them there are. */
  readonly count: number;
}

/**
 * The numbers of the questions an item stands for, as the kernel gives them,
 * or `undefined` where it stands for none.
 */
export function numbersOf({
  number,
  last_number: last = number,
}: Pick<ItemView, "number" | "last_number">): QuestionNumbers | undefined {
  return number === undefined || last === undefined
    ? undefined
    : { first: number, last };
}

/**
 * The questions each of `items` stands for, the first of which has the number
 * `first`: one, answered where `answered` names the item, but for those of
 * which `questions` gives the number, and none for those of which `titles`
 * gives the title.
 */
export function questionsOf(
  items: readonly ItemKey[],
  first: number,
  answered: readonly ItemKey[],
  questions: AvailableMoves["questions"] = {},
  titles: AvailableMoves["titles"] = {},
): readonly ItemQuestions[] {
  const answeredItems = new Set(answered);
  let next = first;
  return items.map((item) => {
    const title = titles[item];
    const stated =
      title === undefined
        ? (questions[item] ?? {
            count: 1,
            answered: answeredItems.has(item) ? 1 : 0,
          })
        : { count: 0, answered: 0, title };
    const number = next;
    next += stated.count;
    return { item, first: number, last: next - 1, ...stated };
  });
}

/** What `words` call the item of `questions`: its questions, or its title. */
export function nameOf(
  questions: ItemQuestions,
  words: Strings["progress"],
): string {
  return questions.title ?? words.question(questions);
}
