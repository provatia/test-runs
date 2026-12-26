/**
 * Importing a content package: the file, then what the import stored, what
 * will not work in tests before the rest, or each diagnostic of a package the
 * kernel refuses, with its file, its line, and its column, to be corrected
 * where the package was written.
 */
import type {
  ImportedContent,
  ImportedPackage,
} from "@provatia/platform-client";
import { Fragment, type ReactNode, useState } from "react";

import { Diagnostics } from "../../api/diagnostics.tsx";
import { useOperation } from "../../api/operation.ts";
import { errorAt } from "../../api/refusal.tsx";
import {
  Button,
  FileField,
  Highlight,
  Notice,
  Row,
  Rows,
} from "../../components/index.ts";
import { Form } from "../../forms/form.tsx";
import { onceSent } from "../../forms/once-sent.ts";
import { useStrings } from "../../locales/localization.tsx";
import { itemBankStrings } from "../../locales/part-strings.ts";
import { Page } from "../../navigation/page.tsx";
import { ActionLink, Link } from "../../navigation/routing.tsx";
import { faultsOf } from "./description.tsx";

/**
 * What an import stored, under `heading`, each content object a link to its
 * version, with what will not work in it.
 */
function Stored({
  heading,
  content,
}: {
  readonly heading: string;
  readonly content: readonly ImportedContent[];
}): ReactNode {
  const strings = useStrings();
  const { itemBank: words } = itemBankStrings.useStrings();
  return content.length === 0 ? null : (
    <section className="staff-section">
      <h2>{heading}</h2>
      <Rows<ImportedContent>
        label={heading}
        rows={content}
        rowKey={({ id }) => id}
      >
        {(stored) => {
          const { id, title, kind, version, qti_identifier: name } = stored;
          const faults = faultsOf(stored);
          return (
            <Row
              title={
                <Link to={`/item-bank/${id}/versions/${String(version)}`}>
                  {title}
                </Link>
              }
            >
              {faults.length === 0 ? (
                <>
                  {words.kinds[kind]}, <code>{name}</code>
                  {version === 1
                    ? null
                    : `, ${strings.content.versionNumber(version)}`}
                </>
              ) : (
                faults.map((fault, index) => (
                  <Fragment key={fault}>
                    {index === 0 ? null : " \u00b7 "}
                    <Highlight>{words.faults[fault]}</Highlight>
                  </Fragment>
                ))
              )}
            </Row>
          );
        }}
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
  // A package that cannot be read has no file to name.
  const problem = importing.refusal?.problem;
  const isUnread =
    problem?.code === "invalid_content" && (problem.errors ?? []).length === 0;
  const rules = {
    ...words.importRules,
    ...(isUnread ? { invalid_content: words.unreadPackage } : {}),
  };
  const content = imported?.content ?? [];
  const toCheck = content.filter((each) => faultsOf(each).length > 0);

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
      <Form operation={importing} rules={rules} onSubmit={importFile}>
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
          <Notice>{words.imported(content.length)}</Notice>
          {content.some(({ kind }) => kind === "item") ? (
            <div className="staff-actions">
              <ActionLink to="/item-bank/assembly">
                {assembly.assemble}
              </ActionLink>
            </div>
          ) : null}
          <Stored heading={words.toCheck(toCheck.length)} content={toCheck} />
          <Stored
            heading={toCheck.length === 0 ? words.storedHeading : words.rest}
            content={content.filter((each) => faultsOf(each).length === 0)}
          />
        </>
      )}
    </Page>
  );
}
