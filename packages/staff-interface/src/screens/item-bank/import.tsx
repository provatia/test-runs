/**
 * Importing a content package: the file, then what was in it, first what the
 * import put back to an earlier version, then what will not work in tests, and
 * last what was here already, or each diagnostic of a package the
 * kernel refuses, with its file, its line, and its column, to be corrected
 * where the package was written. One that gives other content the names of
 * what is here is sent again once it is said what it is to that.
 */
import type {
  IdentifiersInUse,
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
import { passedOn } from "./passed-on.ts";
import { asIdentifier, type Relation, SameNames } from "./same-names.tsx";

/**
 * Content of an import, under `heading`, each object a link to its version,
 * with the version it replaced and what will not work in it.
 */
function Stored({
  heading,
  warning,
  content,
}: {
  readonly heading: string;
  /** What is to be done about all of it. */
  readonly warning?: string;
  readonly content: readonly ImportedContent[];
}): ReactNode {
  const strings = useStrings();
  const { itemBank: words } = itemBankStrings.useStrings();
  return content.length === 0 ? null : (
    <section className="staff-section">
      <h2>{heading}</h2>
      {warning === undefined ? null : <p>{warning}</p>}
      <Rows<ImportedContent>
        label={heading}
        rows={content}
        rowKey={({ id }) => id}
      >
        {(stored) => {
          const { id, title, kind, version, qti_identifier: name } = stored;
          const { restored_version: earlier } = stored;
          const faults = faultsOf(stored);
          const versionPath = (number: number) =>
            `/item-bank/${id}/versions/${String(number)}`;
          return (
            <Row
              title={<Link to={versionPath(version)}>{title}</Link>}
              actions={
                earlier === undefined ? undefined : (
                  <ActionLink
                    to={versionPath(version - 1)}
                    label={words.replacedVersionOf(version - 1, title)}
                  >
                    {words.replacedVersion(version - 1)}
                  </ActionLink>
                )
              }
            >
              {earlier === undefined ? null : <p>{words.isAgain(earlier)}</p>}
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

/** That names of a package are in use here by other content. */
interface Asked {
  readonly inUse: IdentifiersInUse;
  /** The name that the package was sent with, or `""`. */
  readonly takenName: string;
}

/**
 * The address of an import of a package under `name`, if it has one, whose
 * content is new versions of what is here where it `isNewer`.
 */
function pathOf(isNewer: boolean, name: string): string {
  const query = new URLSearchParams({
    ...(isNewer ? { new_versions: "true" } : {}),
    ...(name === "" ? {} : { identifier_prefix: `${name}-` }),
  }).toString();
  return query === "" ? "/v1/packages" : `/v1/packages?${query}`;
}

/** The screen that imports a package. */
export function ImportPackage(): ReactNode {
  const strings = useStrings();
  const { assembly, itemBank: words } = itemBankStrings.useStrings();
  const importing = useOperation();
  const [file, setFile] = useState<File>();
  const [imported, setImported] = useState<ImportedPackage>();
  const [asked, setAsked] = useState<Asked>();
  /** The name of the package in the last request, or `""`. */
  const [sentName, setSentName] = useState("");
  const [relation, setRelation] = useState<Relation>({
    isSame: undefined,
    name: "",
  });
  // A package that cannot be read has no file to name.
  const problem = importing.refusal?.problem;
  const isUnread =
    problem?.code === "invalid_content" && (problem.errors ?? []).length === 0;
  const rules = {
    ...words.importRules,
    identifier_prefix: words.sameNames.nameRule,
    "/name": words.sameNames.nameMissing,
    ...(sentName === "" ? {} : { invalid_content: words.sameNames.noName }),
    ...(isUnread ? { invalid_content: words.unreadPackage } : {}),
  };
  const content = imported?.content ?? [];
  const isBroughtBack = (each: ImportedContent) =>
    each.restored_version !== undefined;
  const isFaulty = (each: ImportedContent) => faultsOf(each).length > 0;
  const broughtBack = content.filter(isBroughtBack);
  const others = content.filter((each) => !isBroughtBack(each));
  const toCheck = others.filter(isFaulty);
  const sound = others.filter((each) => !isFaulty(each));
  const stored = content.filter(({ unchanged }) => !unchanged).length;

  const choose = (chosen: File) => {
    setFile(chosen);
    setAsked(undefined);
    setSentName("");
    const name = asIdentifier(chosen.name.replace(/\.zip$/iu, ""));
    setRelation({ isSame: undefined, name });
  };
  const importFile = async () => {
    setImported(undefined);
    if (file === undefined) {
      importing.refuse("/file");
      return;
    }
    const takenName = asked?.takenName ?? "";
    const isSame = asked === undefined ? false : relation.isSame;
    if (isSame === undefined) {
      setAsked(asked && { ...asked });
      return;
    }
    const isOther = asked !== undefined && !isSame;
    const name = isOther ? asIdentifier(relation.name) : takenName;
    if (isOther && (name === "" || name === takenName)) {
      importing.refuse(name === "" ? "/name" : "identifier_prefix");
      return;
    }
    setSentName(name);
    const answer = await importing.answerTo<ImportedPackage>(
      "POST",
      pathOf(isSame, name),
      passedOn({ content: file, mediaType: "application/zip" }),
    );
    if (answer?.ok === true) {
      setImported(answer.value);
      setFile(onceSent<File | undefined>(file, undefined));
      setAsked(undefined);
    } else if (answer?.problem?.identifiers_in_use !== undefined) {
      importing.refuse();
      setAsked({ inUse: answer.problem.identifiers_in_use, takenName: name });
      setRelation({ isSame: undefined, name: relation.name });
    }
  };

  return (
    <Page
      title={words.import}
      parent={{ to: "/item-bank", title: strings.areas.itemBank }}
    >
      <Form
        operation={importing}
        missing={importing.refusal === undefined ? asked : undefined}
        rules={rules}
        underWay={words.importing}
        onSubmit={importFile}
      >
        <FileField
          label={strings.files.choose}
          emptyText={strings.files.none}
          description={words.fileDescription}
          acceptedFileTypes={[".zip", "application/zip"]}
          {...(file === undefined ? {} : { fileName: file.name })}
          {...errorAt(importing.refusal, rules, "/file")}
          onSelect={choose}
        />
        {asked === undefined ? null : (
          <SameNames
            {...asked}
            relation={relation}
            errorMessage={
              errorAt(importing.refusal, rules, "/name").errorMessage ??
              errorAt(importing.refusal, rules, "identifier_prefix")
                .errorMessage
            }
            onChange={setRelation}
          />
        )}
        <Button variant="primary" type="submit">
          {strings.files.import}
        </Button>
      </Form>
      {imported === undefined ? (
        <Diagnostics entries={importing.refusal?.problem?.errors ?? []} />
      ) : (
        <>
          <Notice>
            {stored === 0 ? words.nothingNew : words.imported(stored)}
          </Notice>
          {content.some(({ kind }) => kind === "item") ? (
            <div className="staff-actions">
              <ActionLink to="/item-bank/assembly">
                {assembly.assemble}
              </ActionLink>
            </div>
          ) : null}
          <Stored
            heading={words.broughtBack(broughtBack.length)}
            warning={words.broughtBackWarning}
            content={broughtBack}
          />
          <Stored heading={words.toCheck(toCheck.length)} content={toCheck} />
          <Stored
            heading={
              sound.length === content.length ? words.storedHeading : words.rest
            }
            content={sound.filter(({ unchanged }) => !unchanged)}
          />
          <Stored
            heading={words.unchanged}
            content={sound.filter(({ unchanged }) => unchanged)}
          />
        </>
      )}
    </Page>
  );
}
