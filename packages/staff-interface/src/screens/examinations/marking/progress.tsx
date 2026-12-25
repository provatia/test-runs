/**
 * The questions of an examination that a person marks, each with how many
 * responses are left, and the button that takes the next.
 */
import type { ItemToMark, MarkingProgress } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Button, Row, Rows } from "../../../components/index.ts";
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { questionName } from "../question.ts";
import { FOLLOWED_AFTER_MILLISECONDS } from "../stage.ts";
import { awaitingOf, type Purpose, useTaking } from "./taking.ts";

/** The screen of the marking of the examination `id`. */
export function Progress({
  id,
  readsExaminations,
}: {
  readonly id: string;
  /** Whether the examination has a screen the staff member may open. */
  readonly readsExaminations: boolean;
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
      onPress={() => {
        // The operation shows a refusal, and never rejects.
        void next(item.item, purpose);
      }}
    >
      {words.takes[purpose]}
    </Button>
  );
  const { items, title } = value;
  return (
    <Page
      title={readsExaminations ? words.title : title}
      parent={parent}
      lead={items.length === 0 ? <p>{words.noItems}</p> : undefined}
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
                {mark + adjudication === 0
                  ? words.allMarked(item.responses.settled)
                  : [
                      ...(mark === 0 ? [] : [words.left(mark)]),
                      ...(adjudication === 0
                        ? []
                        : [words.toDecide(adjudication)]),
                      ...(item.responses.settled === 0
                        ? []
                        : [words.marked(item.responses.settled)]),
                    ].join(" ")}
              </Row>
            );
          }}
        </Rows>
      )}
    </Page>
  );
}
