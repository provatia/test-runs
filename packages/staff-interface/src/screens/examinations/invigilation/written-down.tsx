/**
 * The incidents of an examination, as the invigilator reads them again, and
 * the way to write one down of a room.
 */
import type { ListedIncident } from "@provatia/platform-client";
import { type ReactNode, useCallback } from "react";

import { usePages } from "../../../api/lists.ts";
import { Row } from "../../../components/index.ts";
import { Listing } from "../../../lists/listing.tsx";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { ActionLink, Link } from "../../../navigation/routing.tsx";
import { shownTime } from "../../../time/shown.ts";
import { severalOf, Written } from "./entry-record.tsx";
import { OBSERVED_AFTER_MILLISECONDS } from "./observation.ts";

/**
 * The page that records what happened to everybody in `room` of the
 * examination `id`, or in the whole of it for `""`.
 */
export function incidentPath(id: string, room: string): string {
  const query = new URLSearchParams(room === "" ? {} : { room }).toString();
  return `/examinations/${id}/invigilation/incident${query && `?${query}`}`;
}

/**
 * What was written down of the examination `id`, each by the name of its
 * candidate where the staff member reads it, or by its room. `isBehind` where
 * the screen says that nothing is read any more, and `record` the page that
 * writes down another, for whoever may; without it, nothing is shown as long
 * as nothing was written down.
 */
export function WrittenDown({
  id,
  isBehind = false,
  record,
}: {
  readonly id: string;
  readonly isBehind?: boolean;
  readonly record?: string | undefined;
}): ReactNode {
  const words = examinationsStrings.useStrings().incidents;
  const language = useLanguage();
  const pages = usePages<ListedIncident>(`/v1/examinations/${id}/incidents`, {
    followedAfter: OBSERVED_AFTER_MILLISECONDS,
  });
  const row = useCallback(
    (incident: ListedIncident) => (
      <Row
        title={
          incident.entry === undefined ? (
            severalOf(incident, words)
          ) : (
            <Link to={`/examinations/${id}/invigilation/${incident.entry}`}>
              {incident.name ?? incident.entry}
            </Link>
          )
        }
        value={
          <time dateTime={incident.occurred_at}>
            {shownTime(incident.occurred_at, language, "minute")}
          </time>
        }
      >
        <Written incident={incident} />
      </Row>
    ),
    [id, language, words],
  );
  const hasNothing =
    pages.rows === undefined
      ? isBehind || pages.refusal === undefined
      : pages.rows.length === 0;
  return hasNothing && record === undefined ? null : (
    <section className="staff-section">
      <h2>{words.title}</h2>
      {record === undefined ? null : (
        <div>
          <ActionLink to={record}>{words.recordHeading}</ActionLink>
        </div>
      )}
      {hasNothing ? null : (
        <Listing
          label={words.title}
          pages={pages}
          rowKey={(incident) => incident.id}
          emptyText=""
          isRefusalSaid={isBehind}
        >
          {row}
        </Listing>
      )}
    </section>
  );
}
