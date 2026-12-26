/** What each kind of answer lacks, states, and holds of a stored one. */
import type { Question } from "@provatia/platform-client";

import {
  type Asked,
  type Fault,
  type Kind,
  type Place,
  type Stated,
} from "./asked.ts";
import { gapsFaults, gapsMembers, gapsOf } from "./gaps.ts";
import {
  essayFaults,
  essayMembers,
  essayOf,
  spokenFaults,
  spokenMembers,
  spokenOf,
} from "./essays-and-speech.ts";
import { markedWordsOf, wordsFaults, wordsMembers } from "./marked-words.ts";
import {
  oneAnswerMembers,
  oneAnswerOf,
  optionFaults,
  severalAnswersMembers,
  severalAnswersOf,
} from "./options.ts";
import {
  labelFaults,
  labelMembers,
  labelsOf,
  placeFaults,
  placeMembers,
  placesOf,
} from "./picture.ts";
import { pairFaults, pairMembers, pairsOf } from "./pairs.ts";
import {
  statementFaults,
  statementMembers,
  statementsOf,
} from "./statements.ts";
import { acceptedFaults, typedMembers, typedOf } from "./typed.ts";

/** The answers of a kind. */
export interface Answers {
  /** What they lack, in the order of the screen. */
  readonly faults: (asked: Asked, place: Place) => readonly Fault[];
  /** The members that state them, once they are whole. */
  readonly members: (asked: Asked) => object;
}

/** The answers of each kind but parts, each of which has answers of its own. */
export const ANSWERS: Readonly<Record<Exclude<Kind, "parts">, Answers>> = {
  one_answer: { faults: optionFaults, members: oneAnswerMembers },
  several_answers: { faults: optionFaults, members: severalAnswersMembers },
  statements: { faults: statementFaults, members: statementMembers },
  typed: { faults: acceptedFaults, members: typedMembers },
  essay: { faults: essayFaults, members: essayMembers },
  spoken: { faults: spokenFaults, members: spokenMembers },
  pairs: { faults: pairFaults, members: pairMembers },
  gaps: { faults: gapsFaults, members: gapsMembers },
  words: { faults: wordsFaults, members: wordsMembers },
  places: { faults: placeFaults, members: placeMembers },
  labels: { faults: labelFaults, members: labelMembers },
};

/**
 * The kind of `question`, or of a part of one, and what a draft holds of its
 * answers, or `undefined` for what is not written here.
 */
export function answersOf(
  question: Question | Stated<"parts">["parts"][number],
): (Partial<Asked> & Pick<Asked, "kind">) | undefined {
  switch (question.kind) {
    case "one_answer":
      return { kind: question.kind, ...oneAnswerOf(question) };
    case "several_answers":
      return { kind: question.kind, ...severalAnswersOf(question) };
    case "statements":
      return question.as_pairs === true
        ? { kind: "pairs", ...pairsOf(question) }
        : { kind: question.kind, ...statementsOf(question) };
    case "typed":
      return { kind: question.kind, ...typedOf(question) };
    case "essay":
      return { kind: question.kind, ...essayOf(question) };
    case "spoken":
      return { kind: question.kind, ...spokenOf(question) };
    case "gaps":
      return { kind: question.kind, ...gapsOf(question) };
    case "words":
      return { kind: question.kind, ...markedWordsOf(question) };
    case "places":
      return { kind: question.kind, ...placesOf(question) };
    case "labels":
      return { kind: question.kind, ...labelsOf(question) };
    default:
      return undefined;
  }
}
