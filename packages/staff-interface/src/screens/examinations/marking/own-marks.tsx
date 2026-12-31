/**
 * The marks that the marker gave in an examination and may still change, the
 * last given first, each leading to its response
 * (`specs/platform/staff-interface/results` "Own marks of an examination").
 */
import type { GivenMark } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { usePages } from "../../../api/lists.ts";
import { Row } from "../../../components/index.ts";
import { Listing } from "../../../lists/listing.tsx";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Link } from "../../../navigation/routing.tsx";
import { shownEnd } from "../../../time/shown.ts";
import { questionName } from "../question.ts";
import { responsePath, useWrittenMark } from "./last-mark.tsx";

export function OwnMarks({
  examination,
}: {
  readonly examination: string;
}): ReactNode {
  const strings = examinationsStrings.useStrings();
  const words = strings.marking.ownMarks;
  const language = useLanguage();
  const written = useWrittenMark();
  const pages = usePages<GivenMark>(
    `/v1/examinations/${examination}/own-marks`,
    { isAside: true },
  );
  if (pages.refusal === undefined && !pages.hasOthers && !pages.rows?.length) {
    return null;
  }
  return (
    <section className="staff-section">
      <h2>{words.title}</h2>
      <p>{words.explanation}</p>
      <Listing<GivenMark>
        label={words.title}
        pages={pages}
        rowKey={({ response }) => response}
        emptyText=""
      >
        {(given) => (
          <Row
            title={
              <Link to={responsePath(examination, given)}>
                {questionName(given, strings)}
              </Link>
            }
            value={written(given.values)}
          >
            {shownEnd(given.marked_at, language)}
          </Row>
        )}
      </Listing>
    </section>
  );
}
