/**
 * The candidates: a search by name or reference first, and the way to
 * register one, to import many, to their photos, and to the groups.
 */
import type { ListedCandidateRecord, Scope } from "@provatia/platform-client";
import { type ReactNode, useCallback } from "react";

import { usePages } from "../../api/lists.ts";
import { Row } from "../../components/index.ts";
import { candidatesStarting } from "../../lists/candidate-search.tsx";
import { Listing } from "../../lists/listing.tsx";
import { SearchField } from "../../lists/search-field.tsx";
import { useStrings } from "../../locales/localization.tsx";
import {
  candidatesStrings,
  listEntryStrings,
} from "../../locales/part-strings.ts";
import { useKept } from "../../navigation/kept.ts";
import { Page } from "../../navigation/page.tsx";
import { ActionLink, Link } from "../../navigation/routing.tsx";

/**
 * The screen of the list, for a staff member whose scopes are `scopes`, in an
 * organisation that holds its candidates' photos where `arePhotosHeld`.
 */
export function Candidates({
  scopes,
  arePhotosHeld,
}: {
  readonly scopes: readonly Scope[];
  readonly arePhotosHeld: boolean;
}): ReactNode {
  const strings = useStrings();
  const words = candidatesStrings.useStrings();
  const importWords = listEntryStrings.useStrings();
  const [sought, setSought] = useKept("sought", "");
  const records = usePages<ListedCandidateRecord>(
    sought === "" ? "/v1/candidate-records" : candidatesStarting(sought),
  );
  const row = useCallback(
    (record: ListedCandidateRecord) => (
      <Row title={<Link to={`/candidates/${record.id}`}>{record.name}</Link>}>
        {record.reference}
        {record.has_pnp_document ? `, ${words.hasNeeds}` : null}
      </Row>
    ),
    [words],
  );
  const isWriter = scopes.includes("candidates:write");
  return (
    <Page
      title={strings.areas.candidates}
      actions={
        <>
          <ActionLink to="/candidates/groups" variant="text">
            {words.groups}
          </ActionLink>
          {isWriter && arePhotosHeld ? (
            <ActionLink to="/candidates/photos" variant="text">
              {words.photos.link}
            </ActionLink>
          ) : null}
          {isWriter ? (
            <>
              <ActionLink to="/candidates/new">{words.register}</ActionLink>
              <ActionLink to="/candidates/import" variant="primary">
                {importWords.title}
              </ActionLink>
            </>
          ) : null}
        </>
      }
    >
      <div className="staff-section">
        {sought === "" && records.rows?.length === 0 ? null : (
          <SearchField
            label={words.startsWith}
            sought={sought}
            onSearch={setSought}
          />
        )}
        <Listing
          label={strings.areas.candidates}
          pages={records}
          rowKey={({ id }) => id}
          emptyText={sought === "" ? words.none : words.noMatch}
        >
          {row}
        </Listing>
      </div>
    </Page>
  );
}
