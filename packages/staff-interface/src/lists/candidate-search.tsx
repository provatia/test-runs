/**
 * The search of the candidate records for those to add to a group or to an
 * examination: by the start of a name or reference, once it is typed, each
 * added by a button of its own, or all of those shown at once.
 */
import type { ListedCandidateRecord } from "@provatia/platform-client";
import { type ReactNode, useCallback, useState } from "react";

import { type Pages, usePages } from "../api/lists.ts";
import { type Act, Button, Row } from "../components/index.ts";
import { candidatesStrings } from "../locales/part-strings.ts";
import { useStableCallback } from "../stable-callback.ts";
import { Listing } from "./listing.tsx";
import { SearchField } from "./search-field.tsx";

/** The path of the list of the candidate records that start with `sought`. */
export function candidatesStarting(sought: string): string {
  return `/v1/candidate-records?${new URLSearchParams({ starts_with: sought }).toString()}`;
}

/** The candidate records of `pages`, which `onAdd` is given to add. */
export function CandidatesToAdd({
  label,
  pages,
  emptyText,
  onAdd,
}: {
  /** What the list is of, its accessible name. */
  readonly label: string;
  readonly pages: Pages<ListedCandidateRecord>;
  readonly emptyText: string;
  readonly onAdd: Act<[records: readonly ListedCandidateRecord[]]>;
}): ReactNode {
  const words = candidatesStrings.useStrings();
  const { rows = [] } = pages;
  const add = useStableCallback(onAdd);
  const row = useCallback(
    (record: ListedCandidateRecord) => (
      <Row
        title={record.name}
        actions={
          <Button
            label={words.addMember(record.name)}
            onPress={() => {
              add([record]);
            }}
          >
            {words.add}
          </Button>
        }
      >
        {record.reference}
      </Row>
    ),
    [words, add],
  );
  return (
    <>
      {rows.length < 2 ? null : (
        <Button
          variant="text"
          isDisabled={pages.isOfEarlierList}
          onPress={() => {
            onAdd(rows);
          }}
        >
          {words.addShown(rows.length)}
        </Button>
      )}
      <Listing
        label={label}
        pages={pages}
        rowKey={({ id }) => id}
        emptyText={emptyText}
      >
        {row}
      </Listing>
    </>
  );
}

/** The search, whose rows `onAdd` is given to add. */
export function CandidateSearch({
  onAdd,
}: {
  readonly onAdd: Act<[records: readonly ListedCandidateRecord[]]>;
}): ReactNode {
  const words = candidatesStrings.useStrings();
  const [sought, setSought] = useState("");
  const found = usePages<ListedCandidateRecord>(
    sought === "" ? undefined : candidatesStarting(sought),
  );
  return (
    <>
      <SearchField label={words.startsWith} onSearch={setSought} />
      {sought === "" ? null : (
        <CandidatesToAdd
          label={words.found}
          pages={found}
          emptyText={words.noMatch}
          onAdd={onAdd}
        />
      )}
    </>
  );
}
