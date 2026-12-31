/**
 * The questions of an examination that a person marks, each with how many
 * responses are left to the marker, how many await another, and the button
 * that takes the next, below the mark they gave last.
 */
import type { ItemToMark, MarkingProgress } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Button, Row, Rows } from "../../../components/index.ts";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { questionName } from "../question.ts";
import { FOLLOWED_AFTER_MILLISECONDS } from "../stage.ts";
import { ComparedMarkers } from "./compared-markers.tsx";
import { LastMark } from "./last-mark.tsx";
import { WhoMarks } from "./markers.tsx";
import { awaitingOf, type Purpose, useTaking } from "./taking.ts";

/** The screen of the marking of the examination `id`. */
export function Progress({
  id,
  readsExaminations,
  isAdministrator = false,
}: {
  readonly id: string;
  /** Whether the examination has a screen the staff member may open. */
  readonly readsExaminations: boolean;
  /**
   * Whether the staff member is an administrator, who chooses the markers and
   * sees them beside each other.
   */
  readonly isAdministrator?: boolean;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.marking;
  const { value, refusal, reload } = useLoaded<MarkingProgress>(
    `/v1/examinations/${id}/marking-progress`,
    { followedAfter: FOLLOWED_AFTER_MILLISECONDS },
  );
  const taking = useTaking(id);
  const parent =
    readsExaminations && value !== undefined
      ? { to: `/examinations/${id}`, title: value.title }
      : { to: "/examinations", title: words.title };
  if (value === undefined) {
    return <UnreadPage title={words.title} parent={parent} refusal={refusal} />;
  }
  const next = async (item: string, purpose: Purpose) => {
    if ((await taking.take(item, purpose))?.ok !== true) {
      // Another marker may have taken or marked what the list counts.
      reload();
    }
  };
  const button = (item: ItemToMark, purpose: Purpose) => (
    <Button
      label={words.ofItem(
        words.takes[purpose],
        questionName(item, areaStrings),
      )}
      variant={purpose === "mark" ? "primary" : "secondary"}
      onPress={() => next(item.item, purpose)}
    >
      {words.takes[purpose]}
    </Button>
  );
  const { items, last_mark: last, title } = value;
  return (
    <Page
      title={readsExaminations ? words.title : title}
      parent={parent}
      lead={
        items.length === 0 ? (
          <p>{words.noItems}</p>
        ) : last === undefined ? undefined : (
          <p>
            <LastMark examination={id} last={last} says={words.lastMark} />
          </p>
        )
      }
    >
      <RefusalNotice refusal={taking.refusal ?? refusal} isOfRows />
      {items.length === 0 ? null : (
        <Rows<ItemToMark>
          label={words.items}
          rows={items}
          rowKey={({ item }) => item}
        >
          {(item) => {
            const { mark, adjudication } = awaitingOf(item);
            const { awaiting_others: others, marked } = item.responses;
            return (
              <Row
                title={questionName(item, areaStrings)}
                actions={
                  mark + adjudication === 0 ? undefined : (
                    <>
                      {adjudication === 0 ? null : button(item, "adjudication")}
                      {mark === 0 ? null : button(item, "mark")}
                    </>
                  )
                }
              >
                {mark + adjudication + others === 0
                  ? words.allMarked(marked)
                  : [
                      ...(mark === 0 ? [] : [words.left(mark)]),
                      ...(adjudication === 0
                        ? []
                        : [words.toDecide(adjudication)]),
                      ...(others === 0 ? [] : [words.awaitingOthers(others)]),
                      ...(marked === 0 ? [] : [words.marked(marked)]),
                    ].join(" ")}
              </Row>
            );
          }}
        </Rows>
      )}
      {isAdministrator ? (
        <>
          <ComparedMarkers id={id} />
          <WhoMarks id={id} />
        </>
      ) : null}
    </Page>
  );
}
