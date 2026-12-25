/** The incidents of an examination, as the invigilator reads them again. */
import type { ListedIncident } from "@provatia/platform-client";
import { type ReactNode, useCallback } from "react";

import { usePages } from "../../../api/loading.ts";
import { Row } from "../../../components/index.ts";
import { shownTime } from "../../../language/time.ts";
import { Listing } from "../../../lists/listing.tsx";
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { Link } from "../../../navigation/routing.tsx";
import { Written } from "./entry-record.tsx";
import { OBSERVED_AFTER_MILLISECONDS } from "./observation.ts";

/**
 * What was written down of the examination `id`, each by the name of its
 * candidate where the staff member reads it; nothing as long as nothing was.
 * `isBehind` where the screen says that nothing is read any more.
 */
export function WrittenDown({
  id,
  isBehind = false,
}: {
  readonly id: string;
  readonly isBehind?: boolean;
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
          <Link to={`/examinations/${id}/invigilation/${incident.entry}`}>
            {incident.name ?? incident.entry}
          </Link>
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
    [id, language],
  );
  const hasNothing =
    pages.rows === undefined
      ? isBehind || pages.refusal === undefined
      : pages.rows.length === 0;
  return hasNothing ? null : (
    <section className="staff-section">
      <h2>{words.title}</h2>
      <Listing
        label={words.title}
        pages={pages}
        rowKey={(incident) => incident.id}
        emptyText=""
        isRefusalSaid={isBehind}
      >
        {row}
      </Listing>
    </section>
  );
}
