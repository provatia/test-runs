/**
 * A list of the API as a screen shows it: the rows of the page read, and
 * the way to the others where the list has more than one.
 */
import type { ReactNode } from "react";

import type { Pages } from "../api/loading.ts";
import { RefusalNotice } from "../api/refusal.tsx";
import { Pagination, Rows } from "../components/index.ts";
import { useStrings } from "../locales/localization.tsx";

/** A list, shown once its first page is read. */
export function Listing<Value>({
  label,
  pages,
  rowKey,
  emptyText,
  isRefusalSaid = false,
  children,
}: {
  /** What the list is of, its accessible name. */
  readonly label: string;
  readonly pages: Pages<Value>;
  readonly rowKey: (row: Value) => string;
  /** What is said while the list has no entry. */
  readonly emptyText: string;
  /** Whether the screen says already why nothing of it is read. */
  readonly isRefusalSaid?: boolean;
  /** Shows an entry as a row. */
  readonly children: (row: Value) => ReactNode;
}): ReactNode {
  const { pages: words } = useStrings();
  const { rows, isOfEarlierList, refusal, number, hasOthers } = pages;
  const { onPrevious, onNext } = pages;
  return (
    <>
      <RefusalNotice refusal={isRefusalSaid ? undefined : refusal} />
      {rows === undefined ? null : rows.length === 0 ? (
        // A page whose last entry went is not the whole list.
        number > 1 ? null : (
          <p>{emptyText}</p>
        )
      ) : (
        <Rows
          label={label}
          rows={rows}
          rowKey={rowKey}
          isAwaitingOthers={isOfEarlierList}
        >
          {children}
        </Rows>
      )}
      {!hasOthers ? null : (
        <Pagination
          label={words.label(label)}
          pageText={words.number(number)}
          previousLabel={words.previous}
          nextLabel={words.next}
          {...(onPrevious === undefined ? {} : { onPrevious })}
          {...(onNext === undefined ? {} : { onNext })}
        />
      )}
    </>
  );
}
