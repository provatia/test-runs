/**
 * Importing a content package: the file, then what the import stored, or
 * each diagnostic of a package the kernel refuses, with its file, its line,
 * and its column, to be corrected where the package was written.
 */
import type {
  ImportedContent,
  ImportedPackage,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { Diagnostics } from "../../api/diagnostics.tsx";
import { useOperation } from "../../api/operation.ts";
import { errorAt } from "../../api/refusal.tsx";
import {
  Button,
  FileField,
  Notice,
  Row,
  Rows,
} from "../../components/index.ts";
import { Form, onceSent } from "../../forms/form.tsx";
import { itemBankStrings } from "../../locales/item-bank/strings.ts";
import { useStrings } from "../../locales/localization.tsx";
import { Page } from "../../navigation/page.tsx";
import { ActionLink, Link } from "../../navigation/routing.tsx";

/** What an import stored, each content object a link to its version. */
function Stored({
  content,
}: {
  readonly content: readonly ImportedContent[];
}): ReactNode {
  const strings = useStrings();
  const { itemBank: words } = itemBankStrings.useStrings();
  return (
    <section className="staff-section">
      <h2>{words.storedHeading}</h2>
      <Rows<ImportedContent>
        label={words.storedHeading}
        rows={content}
        rowKey={({ id }) => id}
      >
        {({ id, title, kind, version, qti_identifier: identifier }) => (
          <Row
            title={
              <Link to={`/item-bank/${id}/versions/${String(version)}`}>
                {title}
              </Link>
            }
          >
            {words.kinds[kind]}, <code>{identifier}</code>
            {version === 1
              ? null
              : `, ${strings.content.versionNumber(version)}`}
          </Row>
        )}
      </Rows>
    </section>
  );
}

/** The screen that imports a package. */
export function ImportPackage(): ReactNode {
  const strings = useStrings();
  const { assembly, itemBank: words } = itemBankStrings.useStrings();
  const importing = useOperation();
  const [file, setFile] = useState<File>();
  const [imported, setImported] = useState<ImportedPackage>();
  const { importRules: rules } = words;

  const importFile = async () => {
    setImported(undefined);
    if (file === undefined) {
      importing.refuse("/file");
      return;
    }
    const stored = await importing.send<ImportedPackage>(
      "POST",
      "/v1/packages",
      { file: { content: file, mediaType: "application/zip" } },
    );
    if (stored !== undefined) {
      setImported(stored.value);
      setFile(onceSent<File | undefined>(file, undefined));
    }
  };

  return (
    <Page
      title={words.import}
      parent={{ to: "/item-bank", title: strings.areas.itemBank }}
    >
      <Form
        operation={importing}
        rules={rules}
        onSubmit={() => {
          // The operation shows a refusal, and never rejects.
          void importFile();
        }}
      >
        <FileField
          label={strings.files.choose}
          emptyText={strings.files.none}
          description={words.fileDescription}
          acceptedFileTypes={[".zip", "application/zip"]}
          {...(file === undefined ? {} : { fileName: file.name })}
          {...errorAt(importing.refusal, rules, "/file")}
          onSelect={setFile}
        />
        <Button variant="primary" type="submit">
          {strings.files.import}
        </Button>
      </Form>
      {importing.isPending ? (
        <Notice>{words.importing}</Notice>
      ) : imported === undefined ? (
        <Diagnostics entries={importing.refusal?.problem?.errors ?? []} />
      ) : (
        <>
          <Notice>{words.imported(imported.content.length)}</Notice>
          {imported.content.some(({ kind }) => kind === "item") ? (
            <div className="staff-actions">
              <ActionLink to="/item-bank/assembly">
                {assembly.assemble}
              </ActionLink>
            </div>
          ) : null}
          <Stored content={imported.content} />
        </>
      )}
    </Page>
  );
}
