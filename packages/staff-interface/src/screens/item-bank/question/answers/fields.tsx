/**
 * The fields of the answers of each kind, and what stands behind a name and a
 * value below them. A kind of "More kinds" is a part of its own, which loads
 * once it is chosen.
 */
import type { ReactNode } from "react";

import { part } from "../../../../navigation/parts.tsx";
import type { Kind } from "./asked.ts";
import { isStated } from "./choose.ts";
import { Essay, Spoken } from "./essays-and-speech-fields.tsx";
import { Options } from "./options-fields.tsx";
import type { AnswersProps, RowsProps } from "./props.ts";
import { Choose, PointsForField, WrongAnswers } from "./rows.tsx";
import { Statements } from "./statements-fields.tsx";
import { Typed } from "./typed-fields.tsx";

/** What shows something of the answers of a question. */
type Shows = (props: AnswersProps) => ReactNode;

/** What is asked above the text of a kind, if anything is. */
export const HEADS: Readonly<Partial<Record<Kind, Shows>>> = {
  gaps: part(async () => (await import("./gaps-fields.tsx")).GapsFilled),
};

/** The fields of the answers of each kind. */
export const FIELDS: Readonly<Record<Kind, Shows>> = {
  one_answer: Options,
  several_answers: Options,
  statements: Statements,
  typed: Typed,
  essay: Essay,
  spoken: Spoken,
  pairs: part(async () => (await import("./pairs-fields.tsx")).Pairs),
  gaps: part(async () => (await import("./gaps-fields.tsx")).Gaps),
  words: part(
    async () => (await import("./marked-words-fields.tsx")).MarkedWords,
  ),
  places: part(async () => (await import("./picture-fields.tsx")).Places),
  labels: part(async () => (await import("./picture-fields.tsx")).Labels),
  parts: part(async () => (await import("./parts-fields.tsx")).PartsOfQuestion),
};

/** What candidates choose, and what the points are for. */
function OfSeveral(props: RowsProps): ReactNode {
  return (
    <>
      <PointsForField {...props} />
      {props.draft.kind === "several_answers" ||
      props.draft.kind === "words" ||
      isStated(props.draft.choose) ? (
        <Choose {...props} />
      ) : null}
    </>
  );
}

/** Nothing. */
function None(): ReactNode {
  return null;
}

/** What stands behind a name and a value below the fields of each kind. */
export const ROWS: Readonly<Record<Kind, (props: RowsProps) => ReactNode>> = {
  one_answer: WrongAnswers,
  several_answers: OfSeveral,
  statements: OfSeveral,
  typed: WrongAnswers,
  essay: None,
  spoken: None,
  pairs: part(async () => (await import("./pairs-fields.tsx")).PairRows),
  gaps: part(async () => (await import("./gaps-fields.tsx")).GapRows),
  words: OfSeveral,
  places: part(async () => (await import("./picture-fields.tsx")).PlaceRows),
  labels: part(async () => (await import("./picture-fields.tsx")).LabelRows),
  parts: PointsForField,
};
