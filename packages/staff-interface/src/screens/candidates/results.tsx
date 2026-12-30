/** The examinations a candidate took, each attempt with its score. */
import type { ResultsInExamination } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { usePages } from "../../api/lists.ts";
import { sentenceCase } from "../../language/sentence-case.ts";
import { Listing } from "../../lists/listing.tsx";
import { useLanguage } from "../../locales/localization.tsx";
import { candidatesStrings } from "../../locales/part-strings.ts";
import { shownDay } from "../../time/shown.ts";
import { AttemptRow, useAttempts } from "../examinations/results/attempts.tsx";

/** The results of the candidate record `id`. */
export function CandidateResults({ id }: { readonly id: string }): ReactNode {
  const words = candidatesStrings.useStrings();
  const language = useLanguage();
  const attempts = useAttempts(
    usePages<ResultsInExamination>(`/v1/candidate-records/${id}/results`),
  );
  return (
    <section className="staff-section">
      <h2>{words.examinationsTaken}</h2>
      <Listing
        label={words.examinationsTaken}
        pages={attempts}
        rowKey={({ attempt }) => attempt.attempt}
        emptyText={words.tookNone}
      >
        {(row) => (
          <AttemptRow
            name={row.entry.examination_title}
            note={sentenceCase(
              shownDay(row.attempt.started_at, language),
              language,
            )}
            examination={row.entry.examination}
            row={row}
          />
        )}
      </Listing>
    </section>
  );
}
