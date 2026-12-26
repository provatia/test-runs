/**
 * The diagnostics of content the kernel refuses, each with its file, its
 * line, and its column, to be corrected where the package was written.
 */
import type { ProblemEntry } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { Table } from "../components/index.ts";
import { useStrings } from "../locales/localization.tsx";

/** A diagnostic, with the place among them that tells it from its like. */
type Diagnostic = Extract<ProblemEntry, { readonly file: string }> & {
  readonly number: number;
};

/** The diagnostics among `entries`, a problem's `errors`. */
export function Diagnostics({
  entries,
}: {
  readonly entries: readonly ProblemEntry[];
}): ReactNode {
  const strings = useStrings();
  const diagnostics: Diagnostic[] = entries
    .filter((entry) => "file" in entry)
    .map((entry, number) => ({ ...entry, number }));
  return diagnostics.length === 0 ? null : (
    <section className="staff-section">
      <h2>{strings.diagnostics.heading}</h2>
      <p>{strings.diagnostics.purpose}</p>
      <Table<Diagnostic>
        label={strings.diagnostics.heading}
        columns={[
          {
            id: "file",
            name: strings.diagnostics.file,
            isRowHeader: true,
            cell: (entry) => <code>{entry.file}</code>,
          },
          {
            id: "line",
            name: strings.diagnostics.line,
            cell: (entry) => entry.line ?? "",
          },
          {
            id: "column",
            name: strings.diagnostics.column,
            cell: (entry) => entry.column ?? "",
          },
          {
            id: "detail",
            name: strings.diagnostics.fault,
            // The kernel words its diagnostics in English.
            cell: (entry) => <span lang="en">{entry.detail}</span>,
          },
        ]}
        rows={diagnostics}
        rowKey={(entry) => String(entry.number)}
      />
    </section>
  );
}
