/** The answers of a question of options, of which one or several are right. */
import { writtenDecimal } from "../../../../language/entered-number.ts";
import { isBlank } from "../words.ts";
import {
  type Asked,
  costOf,
  type Fault,
  isPoints,
  lineFaults,
  lineOf,
  type Place,
  pointsForOf,
  pointsOf,
  type Stated,
  written,
} from "./asked.ts";
import { chooseFaults, chooseMembers, chooseOf } from "./choose.ts";

/** What the options of `asked` lack. */
export function optionFaults(asked: Asked, place: Place): readonly Fault[] {
  const { kind, options, right, rights, hasOptionPoints } = asked;
  const faults: Fault[] = [];
  const isOne = kind === "one_answer";
  const marked = options.filter(({ id }) =>
    isOne ? id === right : rights.includes(id),
  );
  const at = (id: string) => place(`option-${id}`);
  if (marked.length === 0) {
    faults.push({ kind: isOne ? "right" : "rights", at: place("options") });
  }
  for (const { id, text } of marked) {
    if (isBlank(text)) {
      faults.push({ kind: "marked", at: at(id) });
    }
  }
  const empty = options.filter(({ text }) => isBlank(text));
  if (options.length - empty.length < 2) {
    // An option marked right says already that it is to be written.
    const option = empty.find((each) => !marked.includes(each));
    if (option !== undefined) {
      faults.push({ kind: "options", at: at(option.id) });
    }
  }
  if (isOne && hasOptionPoints) {
    for (const { id, points = "" } of written(options)) {
      if (!isPoints(points)) {
        faults.push({ kind: "optionPoints", at: place(`points-${id}`) });
      }
    }
    const given = (all: Asked["options"]) =>
      all.map(({ points = "" }) => (isPoints(points) ? pointsOf(points) : 0));
    const [marking] = marked;
    if (
      marking !== undefined &&
      Math.max(...given(written(options))) > Math.max(...given([marking]))
    ) {
      faults.push({ kind: "best", at: at(marking.id) });
    }
  }
  return [
    ...faults,
    ...lineFaults(options, "option", place),
    ...(isOne
      ? []
      : chooseFaults(asked, written(options).length, marked.length, place)),
  ];
}

/** The members of one right answer to `asked`, which is whole. */
export function oneAnswerMembers(asked: Asked): object {
  return {
    options: written(asked.options).map((option) => ({
      ...lineOf(option),
      ...(asked.hasOptionPoints
        ? { points: pointsOf(option.points ?? "") }
        : {}),
    })),
    right: asked.right,
    ...costOf(asked),
  };
}

/** The `id` of each written option of `asked` that is right, in its order. */
export function rightOptions({ options, rights }: Asked): readonly string[] {
  return written(options)
    .map(({ id }) => id)
    .filter((id) => rights.includes(id));
}

/** The members of several right answers to `asked`, which is whole. */
export function severalAnswersMembers(asked: Asked): object {
  const right = rightOptions(asked);
  return {
    options: written(asked.options).map(lineOf),
    right,
    ...pointsForOf(asked),
    ...chooseMembers(asked, right.length),
  };
}

/** What a draft holds of the one right answer of `question`. */
export function oneAnswerOf({
  options,
  right,
  wrong_costs: costs,
}: Stated<"one_answer">): Partial<Asked> {
  return {
    options: options.map((option) => ({
      ...lineOf(option),
      points: writtenDecimal(option.points),
    })),
    right,
    // Neither has points in a part of a question that gives them as a whole.
    hasOptionPoints: options.some((option) => option.points !== undefined),
    wrongCosts: writtenDecimal(costs),
  };
}

/** What a draft holds of the right answers of `question`. */
export function severalAnswersOf({
  options,
  right,
  points_for: pointsFor = "all",
  choose,
}: Stated<"several_answers">): Partial<Asked> {
  return {
    options,
    rights: right,
    pointsFor,
    choose: chooseOf(choose),
  };
}
