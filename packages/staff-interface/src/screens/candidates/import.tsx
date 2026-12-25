/**
 * Importing candidate records from a file of comma-separated values, and
 * how many of them the import created, changed, and left as they were.
 */
import type { ImportedCandidateRecords } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { Notice } from "../../components/index.ts";
import { CsvImport } from "../../forms/csv-import.tsx";
import { candidatesStrings } from "../../locales/candidates/strings.ts";
import { useStrings } from "../../locales/localization.tsx";
import { ActionLink } from "../../navigation/routing.tsx";

/** A file of two rows, as the import takes it. */
const EXAMPLE = `reference,name,groups
2027-0041,Ani Wulandari,Year 12
2027-0042,"Santoso, Budi",Year 12;Resit`;

/** The screen. */
export function ImportCandidates(): ReactNode {
  const strings = useStrings();
  const words = candidatesStrings.useStrings();
  return (
    <CsvImport<ImportedCandidateRecords>
      parent={{ to: "/candidates", title: strings.areas.candidates }}
      fileDescription={words.fileDescription}
      send={async (importing, file) =>
        (
          await importing.send<ImportedCandidateRecords>(
            "POST",
            "/v1/candidate-records/import",
            { file },
          )
        )?.value
      }
      example={EXAMPLE}
      notes={words.importNotes}
    >
      {(imported) => (
        <>
          <Notice>
            {(["created", "changed", "unchanged"] as const)
              .filter(
                (each) =>
                  imported[each] > 0 ||
                  // An empty file says that nobody was added.
                  (each === "created" &&
                    imported.changed + imported.unchanged === 0),
              )
              .map((each) => words.imported[each](imported[each]))
              .join(" ")}
          </Notice>
          <div className="staff-actions">
            <ActionLink to="/candidates">{words.toList}</ActionLink>
          </div>
        </>
      )}
    </CsvImport>
  );
}
