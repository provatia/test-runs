/**
 * The dialog that finds the question to take the place of another in a test:
 * the later version of that question, where there is one, and the item bank,
 * searched from the topic of the question on. The row of a question that
 * gives other points, for the whole or for one answer, says so, and has no
 * button.
 */
import type { ListedContent, PlacedQuestion } from "@provatia/platform-client";
import { type ReactNode, useCallback } from "react";

import { useLoaded } from "../../api/loading.ts";
import { ReadInPlace } from "../../api/reads.tsx";
import { Button, Modal, Notice } from "../../components/index.ts";
import { ItemSearch } from "../../lists/item-search.tsx";
import { QuestionNote } from "../../lists/question-note.tsx";
import { useStrings } from "../../locales/localization.tsx";
import { itemBankStrings } from "../../locales/part-strings.ts";
import { useStableCallback } from "../../stable-callback.ts";
import { type Answers, areAlike, useMustGive } from "./answer-points.ts";

/** A question that takes a place in a test. */
export type Replacement = Pick<
  PlacedQuestion,
  "item" | "version" | "title" | "points" | "answer_points"
> &
  Pick<ListedContent, "question_kinds">;

/** What an answer gives, where that is not known. */
const NOT_KNOWN: Answers = [];

/** The dialog that gives `onUse` what takes the place of `held`. */
export function ReplacementPicker({
  held,
  restored,
  taken,
  onUse,
  onCancel,
}: {
  readonly held: PlacedQuestion;
  /** The earlier version that its latest is again, if it is one. */
  readonly restored: number | undefined;
  /** The identifiers of the questions the test holds already. */
  readonly taken: ReadonlySet<string>;
  readonly onUse: (taking: Replacement) => void;
  readonly onCancel: () => void;
}): ReactNode {
  const strings = useStrings();
  const { exchange: words, answers: ofAnswers } = itemBankStrings.useStrings();
  const listed = useLoaded<{ readonly data: readonly ListedContent[] }>(
    `/v1/content?ids=${held.item}`,
    { isAside: true },
  );
  const latest = listed.value?.data[0];
  const { points: asked, answer_points: asksOfAnswers = NOT_KNOWN } = held;
  const mustGive = useMustGive();
  /** Why `item` cannot take the place, if it cannot. */
  const faultOf = useCallback(
    ({ points, answer_points: answers = NOT_KNOWN }: ListedContent) =>
      asked !== undefined && points !== asked
        ? words.mustGive(asked)
        : areAlike(answers, asksOfAnswers)
          ? undefined
          : mustGive(asksOfAnswers),
    [asked, asksOfAnswers, words, mustGive],
  );
  const use = useStableCallback((item: ListedContent) => {
    const { id, version, title, points, answer_points, question_kinds } = item;
    onUse({
      item: id,
      version,
      title,
      ...(points === undefined ? {} : { points }),
      ...(answer_points === undefined ? {} : { answer_points }),
      ...(question_kinds === undefined ? {} : { question_kinds }),
    });
  });
  const button = useCallback(
    (item: ListedContent, label: string, text: string) => (
      <Button label={label} onPress={() => use(item)}>
        {text}
      </Button>
    ),
    [use],
  );
  const actionsOf = useCallback(
    (item: ListedContent) =>
      taken.has(item.id) || faultOf(item) !== undefined
        ? undefined
        : button(item, words.useTitle(item.title), words.use),
    [taken, faultOf, button, words],
  );
  const saidOf = useCallback(
    (item: ListedContent) =>
      [
        item.points === undefined
          ? words.noPoints
          : item.answer_points === undefined
            ? `${words.points(item.points)} \u00b7 ${ofAnswers.areUnknown}`
            : words.points(item.points),
        taken.has(item.id) ? words.isTaken : faultOf(item),
      ]
        .filter(Boolean)
        .join(" \u00b7 "),
    [taken, faultOf, words, ofAnswers],
  );
  return (
    <Modal title={words.pickerTitle(held.title)} onCancel={onCancel}>
      <p>
        <QuestionNote
          question={{ ...latest, question_kinds: held.question_kinds }}
        >
          {asked === undefined ? undefined : words.points(asked)}
        </QuestionNote>
      </p>
      <div className="provatia-dialog-actions">
        <Button onPress={onCancel}>{strings.cancel}</Button>
      </div>
      {listed.value === undefined ? (
        <ReadInPlace
          isAwaited={listed.refusal === undefined}
          refusal={listed.refusal}
          onRetry={listed.retry}
        />
      ) : (
        <div className="staff-section">
          {latest === undefined || latest.version <= held.version ? null : (
            <Notice>
              <p>{words.hasLater(latest.version, held.version)}</p>
              {restored === undefined ? null : (
                <p>{words.isAgain(latest.version, restored)}</p>
              )}
              {faultOf(latest) === undefined ? (
                button(
                  latest,
                  words.useVersion(latest.version),
                  words.useVersion(latest.version),
                )
              ) : asked !== undefined && latest.points !== asked ? (
                <p>{words.otherPoints(latest.title, latest.points, asked)}</p>
              ) : (
                <p>
                  {words.scoresOtherwise(latest.title, mustGive(asksOfAnswers))}
                </p>
              )}
            </Notice>
          )}
          <ItemSearch
            topic={latest?.topic ?? ""}
            actionsOf={actionsOf}
            saidOf={saidOf}
          />
        </div>
      )}
    </Modal>
  );
}
