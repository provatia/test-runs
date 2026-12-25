/**
 * The search of the item bank for items, each with the buttons of what is
 * done with it, as an assembly takes items and a rescoring one.
 */
import type { ListedContent } from "@provatia/platform-client";
import { type ReactNode, useCallback, useState } from "react";

import { usePages } from "../api/loading.ts";
import { Row } from "../components/index.ts";
import { useStrings } from "../locales/localization.tsx";
import {
  ANYTHING,
  contentPath,
  ContentSearch,
  isOfQuestions,
  type Sought,
} from "./content-search.tsx";
import { Listing } from "./listing.tsx";
import { QuestionNote } from "./question-note.tsx";

/** The search. */
export function ItemSearch({
  initial = ANYTHING,
  actionsOf,
  saidOf,
  children,
}: {
  /** What is sought until another search is made. */
  readonly initial?: Sought;
  /** The buttons of `item`; another function shows every row again. */
  readonly actionsOf: (item: ListedContent) => ReactNode;
  /** What the row of an item says besides its kinds and its topic. */
  readonly saidOf?: (item: ListedContent) => string | undefined;
  /**
   * What stands between the search and the items found, given these, and
   * whether they are of the search before, so that nothing takes them.
   */
  readonly children?: (
    found: readonly ListedContent[],
    isOfEarlierList: boolean,
  ) => ReactNode;
}): ReactNode {
  const { content: words } = useStrings();
  const [sought, setSought] = useState(initial);
  const found = usePages<ListedContent>(contentPath("item", sought));
  const row = useCallback(
    (item: ListedContent) => (
      <Row title={item.title} actions={actionsOf(item)}>
        <QuestionNote question={item}>{saidOf?.(item)}</QuestionNote>
      </Row>
    ),
    [actionsOf, saidOf],
  );
  return (
    <>
      <ContentSearch initial={initial} onSearch={setSought} />
      {children?.(found.rows ?? [], found.isOfEarlierList)}
      <Listing
        label={words.found}
        pages={found}
        rowKey={({ id }) => id}
        emptyText={
          sought.title === "" && !isOfQuestions(sought)
            ? words.empty
            : words.noneFound
        }
      >
        {row}
      </Listing>
    </>
  );
}
