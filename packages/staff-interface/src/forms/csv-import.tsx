/**
 * The page of an import of comma-separated values: the file to send, then
 * what the import did, or each fault of a file that is refused whole, with
 * its row and its column, and below them what such a file holds.
 */
import type { ProblemEntry, RequestOptions } from "@provatia/platform-client";
import { type ComponentProps, type ReactNode, useState } from "react";

import { type Operation, useOperation } from "../api/operation.ts";
import { errorAt } from "../api/refusal.tsx";
import { Button, FileField, Notice, Table } from "../components/index.ts";
import { csvImportStrings } from "../locales/csv-import/strings.ts";
import { useStrings } from "../locales/localization.tsx";
import { Page } from "../navigation/page.tsx";
import { Form, onceSent } from "./form.tsx";

/** The file an import sends. */
export type SentFile = NonNullable<RequestOptions["file"]>;

/** A fault of a row. */
type RowFault = Extract<ProblemEntry, { readonly row: number }>;

/** The faults of the rows of a refused file. */
function Faults({
  entries,
}: {
  readonly entries: readonly ProblemEntry[];
}): ReactNode {
  const words = csvImportStrings.useStrings();
  const faults: RowFault[] = entries.filter((entry) => "row" in entry);
  return faults.length === 0 ? null : (
    <section className="staff-section">
      <h2>{words.faults}</h2>
      <p>{words.faultsDescription}</p>
      <Table<RowFault>
        label={words.faults}
        columns={[
          {
            id: "row",
            name: words.row,
            isRowHeader: true,
            cell: (fault) => fault.row,
          },
          {
            id: "column",
            name: words.column,
            cell: (fault) => <code>{fault.column_name ?? ""}</code>,
          },
          {
            id: "detail",
            name: words.fault,
            // The API words what is wrong in English.
            cell: (fault) => <span lang="en">{fault.detail}</span>,
          },
        ]}
        rows={faults}
        rowKey={(fault) =>
          `${String(fault.row)} ${fault.column_name ?? ""} ${fault.detail}`
        }
      />
    </section>
  );
}

/** The page, of an import whose answer is an `Answer`. */
export function CsvImport<Answer>({
  parent,
  fileDescription,
  fields,
  send,
  example,
  notes,
  help,
  children,
}: {
  readonly parent: ComponentProps<typeof Page>["parent"];
  /** What the file is, and how much it holds at most. */
  readonly fileDescription: string;
  /** What the import asks beside the file. */
  readonly fields?: ReactNode;
  /** Sends `file`, and resolves with its answer unless it is refused. */
  readonly send: (
    importing: Operation,
    file: SentFile,
  ) => Promise<Answer | undefined>;
  /** A file of a few rows, as the import takes it. */
  readonly example: string;
  /** What the columns of a row do. */
  readonly notes: readonly string[];
  /** What a list of notes cannot say of the file. */
  readonly help?: ReactNode;
  /** What is shown of the answer. */
  readonly children: (imported: Answer) => ReactNode;
}): ReactNode {
  const strings = useStrings();
  const words = csvImportStrings.useStrings();
  const importing = useOperation();
  const [file, setFile] = useState<File>();
  const [imported, setImported] = useState<Answer>();

  const importFile = async () => {
    setImported(undefined);
    if (file === undefined) {
      importing.refuse("/file");
      return;
    }
    const answer = await send(importing, {
      content: file,
      mediaType: "text/csv",
    });
    if (answer !== undefined) {
      setImported(() => answer);
      setFile(onceSent<File | undefined>(file, undefined));
    }
  };

  return (
    <Page title={words.title} parent={parent}>
      <Form
        operation={importing}
        rules={words.rules}
        onSubmit={() => {
          // The operation shows a refusal, and never rejects.
          void importFile();
        }}
      >
        <FileField
          label={strings.files.choose}
          emptyText={strings.files.none}
          description={fileDescription}
          acceptedFileTypes={[".csv", "text/csv"]}
          {...(file === undefined ? {} : { fileName: file.name })}
          {...errorAt(importing.refusal, words.rules, "/file")}
          onSelect={setFile}
        />
        {fields}
        <Button variant="primary" type="submit">
          {strings.files.import}
        </Button>
      </Form>
      {importing.isPending ? (
        <Notice>{words.importing}</Notice>
      ) : imported === undefined ? (
        <Faults entries={importing.refusal?.problem?.errors ?? []} />
      ) : (
        children(imported)
      )}
      <section className="staff-section">
        <h2>{words.purpose}</h2>
        <pre className="staff-document">{example}</pre>
        <ul className="staff-notes">
          {[words.saveAs, ...notes, words.wholeOrNot].map((note) => (
            <li key={note}>{note}</li>
          ))}
        </ul>
        {help}
      </section>
    </Page>
  );
}
