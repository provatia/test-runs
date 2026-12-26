/**
 * The dialog that finds the question to take the place of another in a test:
 * the later version of that question, where there is one, and the item bank,
 * searched from the topic of the question on. The row of a question that
 * gives other points says so, and has no button.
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

/** A question that takes a place in a test. */
export type Replacement = Pick<
  PlacedQuestion,
  "item" | "version" | "title" | "points"
> &
  Pick<ListedContent, "question_kinds">;

/** The dialog that gives `onUse` what takes the place of `held`. */
export function ReplacementPicker({
  held,
  taken,
  onUse,
  onCancel,
}: {
  readonly held: PlacedQuestion;
  /** The identifiers of the questions the test holds already. */
  readonly taken: ReadonlySet<string>;
  readonly onUse: (taking: Replacement) => void;
  readonly onCancel: () => void;
}): ReactNode {
  const strings = useStrings();
  const { exchange: words } = itemBankStrings.useStrings();
  const listed = useLoaded<{ readonly data: readonly ListedContent[] }>(
    `/v1/content?ids=${held.item}`,
    { isAside: true },
  );
  const latest = listed.value?.data[0];
  const { points: asked } = held;
  const isAlike = useCallback(
    ({ points }: ListedContent) => asked === undefined || points === asked,
    [asked],
  );
  const use = useStableCallback((item: ListedContent) => {
    const { id, version, title, points, question_kinds } = item;
    onUse({
      item: id,
      version,
      title,
      ...(points === undefined ? {} : { points }),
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
      taken.has(item.id) || !isAlike(item)
        ? undefined
        : button(item, words.useTitle(item.title), words.use),
    [taken, isAlike, button, words],
  );
  const saidOf = useCallback(
    (item: ListedContent) =>
      [
        item.points === undefined ? words.noPoints : words.points(item.points),
        taken.has(item.id)
          ? words.isTaken
          : asked === undefined || isAlike(item)
            ? undefined
            : words.mustGive(asked),
      ]
        .filter(Boolean)
        .join(" \u00b7 "),
    [taken, asked, isAlike, words],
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
              {asked === undefined || latest.points === asked ? (
                button(
                  latest,
                  words.useVersion(latest.version),
                  words.useVersion(latest.version),
                )
              ) : (
                <p>{words.otherPoints(latest.title, latest.points, asked)}</p>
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
