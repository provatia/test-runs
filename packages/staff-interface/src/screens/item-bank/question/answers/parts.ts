/** A question in parts, each of which asks something of its own. */
import type { Question } from "@provatia/platform-client";

import { writtenDecimal } from "../../../../language/entered-number.ts";
import { aidFaults, type Aids } from "../aids.ts";
import { isBlank } from "../words.ts";
import {
  type Asked,
  type DraftPart,
  emptyOptions,
  type Fault,
  FURTHER_KINDS,
  hasPoints,
  isForEach,
  isPoints,
  type Kind,
  mayCost,
  type Place,
  PLAIN_KINDS,
  pointsOf,
  type Stated,
} from "./asked.ts";
import { ANY_NUMBER } from "./choose.ts";
import { NO_GAPS } from "./gaps.ts";
import { type Answers, ANSWERS, answersOf } from "./kinds.ts";
import { lookFaults, lookOf, lookRead, NO_LOOK } from "./look.ts";
import { drawnIdentifier, identifierAt } from "./identifiers.ts";
import { emptyPairs } from "./pairs.ts";
import { NO_PICTURE } from "./picture.ts";
import { soundsOf, textFaults } from "./texts.ts";

/** The fewest and the most parts that the platform takes. */
export const MIN_PARTS = 2;
export const MAX_PARTS = 20;

/** The kinds that a part may be of: those no marker reads, but parts. */
export const PART_KINDS: readonly Kind[] = [
  ...PLAIN_KINDS,
  ...FURTHER_KINDS,
].filter((kind) => !["essay", "spoken", "parts"].includes(kind));

/**
 * What is asked before anything is written, in `language`: one right answer
 * of four empty options, and statements that are `columns`, such as true or
 * false.
 */
export function emptyAsked(
  language: string,
  columns: readonly string[],
): Asked {
  const judged = columns.map((text, index) => ({
    id: identifierAt(index),
    text,
  }));
  return {
    kind: "one_answer",
    language,
    text: "",
    sounds: [],
    options: emptyOptions(4),
    rights: [],
    hasOptionPoints: false,
    columns: judged,
    statements: emptyOptions(
      2,
      judged.map(({ id }) => id),
    ),
    choose: ANY_NUMBER,
    answer: "number",
    accepted: [""],
    leastWords: "",
    greatestWords: "",
    prepareSeconds: "30",
    speakSeconds: "60",
    beginEarly: false,
    playback: false,
    guide: "",
    pairs: emptyPairs(),
    gaps: NO_GAPS,
    rightWords: [],
    picture: NO_PICTURE,
    look: NO_LOOK,
    points: "1",
    wrongCosts: "",
  };
}

/** The place of the field of the part `id` that `place` is a place in. */
export function placeInPart(place: Place, id: string): Place {
  return (name) => place(`part-${id}-${name}`);
}

/** What the `id` of each place in the text of the part `id` begins with. */
export function prefixOf(id: string): string {
  return `${id}-`;
}

/**
 * An `id` of a part that nothing of `taken` or `spent` has: the next number in
 * a new question, and otherwise as {@link namingAfter} says.
 */
export function freePart(
  taken: readonly string[],
  spent: readonly string[] | undefined,
): string {
  if (spent !== undefined) {
    return drawnIdentifier([...taken, ...spent], "p");
  }
  let number = 1;
  while (taken.includes(`p${String(number)}`)) {
    number += 1;
  }
  return `p${String(number)}`;
}

/** The parts a question begins with, which ask what `empty` does. */
export function emptyParts(empty: Asked): readonly DraftPart[] {
  return ["p1", "p2"].map((id) => ({ ...empty, id }));
}

/**
 * `part` as the question `asked` has it: in its language, with the names it
 * has spent, and giving nothing of its own where the points are for all parts
 * together.
 */
export function within(asked: Asked, part: DraftPart): DraftPart {
  return {
    ...part,
    language: asked.language,
    ...(asked.spent === undefined ? {} : { spent: asked.spent }),
    ...(isForEach(asked)
      ? {}
      : { hasOptionPoints: false, pointsFor: "all", wrongCosts: "" }),
  };
}

/** What the points of `asked` lack, where it has any. */
export function pointsFaults(asked: Asked, place: Place): readonly Fault[] {
  return hasPoints(asked) && !isPoints(asked.points)
    ? [{ kind: "points", at: place("points") }]
    : [];
}

/** What a wrong answer to `asked` costs lacks. */
export function costFaults(asked: Asked, place: Place): readonly Fault[] {
  const { wrongCosts } = asked;
  return mayCost(asked) && wrongCosts.trim() !== "" && !isPoints(wrongCosts)
    ? [{ kind: "wrongCosts", at: place("wrongCosts") }]
    : [];
}

/** The answers of `part`, which is of no kind that has parts. */
function answersIn(part: DraftPart): Answers {
  return ANSWERS[part.kind as Exclude<Kind, "parts">];
}

/**
 * The members of what `asked` asks: its kind, its text, the `members` of
 * its answers, and its points where it gives any as a whole.
 */
function membersWith(
  asked: Asked,
  members: Answers["members"],
  givesPoints: boolean,
): Pick<Question, "kind"> {
  const { kind, text, points } = asked;
  return {
    kind: kind === "pairs" ? "statements" : kind,
    ...(isBlank(text) ? {} : { text }),
    ...(givesPoints && hasPoints(asked) ? { points: pointsOf(points) } : {}),
    ...members(asked),
    ...lookOf(asked),
  };
}

/** The texts of `asked` and of its parts, each with what it plays. */
export function textsOf(asked: Asked): readonly [Asked, ...DraftPart[]] {
  return asked.kind === "parts" ? [asked, ...(asked.parts ?? [])] : [asked];
}

/** What the parts of `asked`, whose texts have `aids`, lack. */
function partFaults(asked: Asked, place: Place, aids: Aids): readonly Fault[] {
  const texts = textsOf(asked).map(({ text }) => text);
  return (asked.parts ?? []).flatMap((each, index) => {
    const part = within(asked, each);
    const at = placeInPart(place, part.id);
    return [
      ...textFaults(part.text, part.sounds, at, {
        before: texts.slice(0, index + 1),
      }),
      ...aidFaults(part.text, aids, at),
      ...answersIn(part).faults(part, at),
      ...(isForEach(asked)
        ? [...pointsFaults(part, at), ...costFaults(part, at)]
        : []),
      ...lookFaults(part, at),
    ].map((fault) => ({ ...fault, part: index + 1 }));
  });
}

/** The member of the parts of `asked`, which are whole. */
function partMembers(asked: Asked): object {
  return {
    parts: (asked.parts ?? []).map((each) => {
      const part = within(asked, each);
      return {
        id: part.id,
        ...membersWith(part, answersIn(part).members, isForEach(asked)),
      };
    }),
  };
}

/** What the answers of the question `asked`, whose texts have `aids`, lack. */
export function answerFaults(
  asked: Asked,
  place: Place,
  aids: Aids,
): readonly Fault[] {
  const { kind } = asked;
  return kind === "parts"
    ? partFaults(asked, place, aids)
    : ANSWERS[kind].faults(asked, place);
}

/** The members of what the question `asked` asks, which is whole. */
export function askedMembers(asked: Asked): Pick<Question, "kind"> {
  const { kind } = asked;
  return membersWith(
    asked,
    kind === "parts" ? partMembers : ANSWERS[kind].members,
    true,
  );
}

/**
 * What a draft holds of the parts of `question`, beside what `empty` has of
 * other kinds, or `undefined` where one is not written here.
 */
export function partsOf(
  { parts, points }: Stated<"parts">,
  sounds: Asked["sounds"],
  empty: Asked,
): (Partial<Asked> & Pick<Asked, "kind">) | undefined {
  const read = parts.flatMap((part): readonly DraftPart[] => {
    const answers = answersOf(part);
    const { id, text = "", look } = part;
    return answers === undefined
      ? []
      : [
          {
            ...empty,
            ...answers,
            id,
            text,
            sounds: soundsOf(text, sounds),
            points:
              part.points === undefined
                ? empty.points
                : writtenDecimal(part.points),
            look: lookRead(answers.kind, look),
          },
        ];
  });
  return read.length < parts.length
    ? undefined
    : {
        kind: "parts",
        parts: read,
        pointsFor: points === undefined ? "each" : "all",
      };
}
