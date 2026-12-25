/** How many of its options, words, or places a question has candidates choose. */
import type { Question } from "@provatia/platform-client";

import {
  type Asked,
  type DraftChoose,
  type Fault,
  isTooLong,
  isWithin,
  type Place,
  pointsForIn,
  whole,
} from "./asked.ts";

/** How many are chosen, as the API states it. */
type HowMany = Extract<Question, { kind: "several_answers" }>["choose"];

/** Any number. */
export const ANY_NUMBER: DraftChoose = { least: "", greatest: "", text: "" };

/**
 * Whether candidates choose at most as many of `asked` as are right, since
 * whoever chose everything would otherwise have every point.
 */
export function choosesNoMoreThanRight(asked: Asked): boolean {
  return pointsForIn(asked) === "each_right";
}

/** Whether `choose` states a number. */
export function isStated({ least, greatest }: DraftChoose): boolean {
  return least.trim() !== "" || greatest.trim() !== "";
}

/** What a draft holds of `choose`. */
export function chooseOf(choose: HowMany): DraftChoose {
  return {
    least: choose?.least?.toString() ?? "",
    greatest: choose?.greatest?.toString() ?? "",
    text: choose?.text ?? "",
  };
}

/**
 * What the numbers of `asked` lack, where there are `count` to choose from
 * and a candidate has to choose `right` of them for the whole answer.
 */
export function chooseFaults(
  asked: Asked,
  count: number,
  right: number,
  place: Place,
): readonly Fault[] {
  const { least, greatest, text } = asked.choose;
  const isRight =
    (least.trim() === "" || isWithin(least, 1, Math.min(count, right))) &&
    (greatest.trim() === "" ||
      choosesNoMoreThanRight(asked) ||
      isWithin(greatest, Math.max(whole(least) ?? 1, right), count));
  return [
    ...(isRight ? [] : [{ kind: "choose", at: place("choose") } as const]),
    ...(isTooLong(text)
      ? [{ kind: "long", at: place("choose-text") } as const]
      : []),
  ];
}

/**
 * The member of how many `asked`, of whose answers `right` are right, has
 * candidates choose, if it states any.
 */
export function chooseMembers(asked: Asked, right?: number): object {
  const { choose } = asked;
  const least = whole(choose.least);
  const greatest = choosesNoMoreThanRight(asked)
    ? right
    : whole(choose.greatest);
  const text = choose.text.trim();
  return least !== undefined || greatest !== undefined
    ? {
        choose: {
          ...(least === undefined ? {} : { least }),
          ...(greatest === undefined ? {} : { greatest }),
          ...(text === "" ? {} : { text }),
        },
      }
    : {};
}
