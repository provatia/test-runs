/**
 * The access needs of a candidate record: said in one line, stated in a
 * form, and taken as a PNP document from another system.
 */
import type { CandidateRecord } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import {
  type Operation,
  type Read,
  useOperation,
} from "../../api/operation.ts";
import { errorAt, RefusalNotice } from "../../api/refusal.tsx";
import { Button, FileField, headingAfter } from "../../components/index.ts";
import {
  NeedFields,
  OtherNeedsNote,
} from "../../forms/access-needs/fields.tsx";
import {
  enteredNeeds,
  needRules,
  saidNeeds,
  statedNeeds,
} from "../../forms/access-needs/needs.ts";
import { Details, Form, onceSent, useEntered } from "../../forms/form.tsx";
import { accessNeedsStrings } from "../../locales/access-needs/strings.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import { useToast } from "../../toast.tsx";

/** The pointer of the needs in the request that changes them. */
const NEEDS = "/access_needs";

/** The pointer of the PNP document in the request that changes it. */
const DOCUMENT = "/pnp_document";

/** What a change of a record's access needs sends. */
type Change =
  { readonly access_needs: object } | { readonly pnp_document: string | null };

/** Changes the needs of the record, and gives it once they are changed. */
type ChangeNeeds = (
  by: Operation,
  change: Change,
) => Promise<CandidateRecord | undefined>;

/** The form of the needs of `record`. */
function NeedsForm({
  record,
  onChange,
}: {
  readonly record: CandidateRecord;
  readonly onChange: ChangeNeeds;
}): ReactNode {
  const words = accessNeedsStrings.useStrings();
  const saving = useOperation();
  const [entered, setEntered] = useEntered(enteredNeeds(record.access_needs));
  const save = async () => {
    const saved = await onChange(saving, {
      access_needs: statedNeeds(entered),
    });
    if (saved !== undefined) {
      // As it is read again, so that a later change of the record, such as
      // taking this one back, does not take the form for one still changed.
      setEntered(onceSent(entered, enteredNeeds(saved.access_needs)));
    }
  };
  return (
    <Form
      operation={saving}
      rules={needRules(saving.refusal, NEEDS, words)}
      onSubmit={() => {
        // The operation shows a refusal, and never rejects.
        void save();
      }}
    >
      <NeedFields
        value={entered}
        refusal={saving.refusal}
        pointer={NEEDS}
        onChange={setEntered}
      />
      <Button type="submit">{words.save}</Button>
    </Form>
  );
}

/** The PNP document `held`, and the form that puts another in its place. */
function DocumentForm({
  held,
  onChange,
}: {
  readonly held: string | null;
  readonly onChange: ChangeNeeds;
}): ReactNode {
  const strings = useStrings();
  const words = accessNeedsStrings.useStrings();
  const saving = useOperation();
  const [file, setFile] = useState<File>();
  const rules = { "/file": words.documentRule, [DOCUMENT]: words.documentRule };
  // A document that violates the profile is refused with the place of each
  // violation in it.
  const violations = (saving.refusal?.problem?.errors ?? []).flatMap((entry) =>
    "field" in entry && entry.field === DOCUMENT
      ? [
          {
            detail: entry.detail,
            place:
              entry.line === undefined || entry.column === undefined
                ? ""
                : strings.diagnostics.place(entry.line, entry.column),
          },
        ]
      : [],
  );
  const save = async () => {
    if (file === undefined) {
      saving.refuse("/file");
      return;
    }
    let document;
    try {
      document = await file.text();
    } catch {
      saving.refuseFile();
      return;
    }
    if ((await onChange(saving, { pnp_document: document })) !== undefined) {
      setFile(onceSent<File | undefined>(file, undefined));
    }
  };
  return (
    <>
      <p>{words.documentPurpose}</p>
      {held === null ? null : <pre className="staff-document">{held}</pre>}
      <Form
        operation={saving}
        rules={rules}
        onSubmit={() => {
          // The operation shows a refusal, and never rejects.
          void save();
        }}
      >
        {violations.length === 0 ? null : (
          <ul className="staff-notes">
            {violations.map(({ detail, place }) => (
              <li key={`${place} ${detail}`}>
                <span lang="en">{detail}</span> <span>{place}</span>
              </li>
            ))}
          </ul>
        )}
        <FileField
          label={strings.files.choose}
          emptyText={strings.files.none}
          description={words.documentFile}
          acceptedFileTypes={[".xml", "application/xml", "text/xml"]}
          {...(file === undefined ? {} : { fileName: file.name })}
          {...errorAt(saving.refusal, rules, "/file")}
          {...errorAt(saving.refusal, rules, DOCUMENT)}
          onSelect={setFile}
        />
        <Button type="submit" variant="secondary">
          {held === null ? words.addDocument : words.replaceDocument}
        </Button>
      </Form>
    </>
  );
}

/** The access needs of `record`, which a staff member who may changes. */
export function AccessNeedsSection({
  record,
  read,
  isWriter,
  onChanged,
}: {
  readonly record: CandidateRecord;
  /** What a change of the record is made on. */
  readonly read: Read;
  readonly isWriter: boolean;
  readonly onChanged: (record: CandidateRecord, tag?: string) => void;
}): ReactNode {
  const words = accessNeedsStrings.useStrings();
  const language = useLanguage();
  const say = useToast();
  const removing = useOperation();
  const held = record.pnp_document;
  const said = saidNeeds(record.access_needs, words, language);

  const change = async (
    by: Operation,
    body: Change,
    on: Read = read,
    isUndo = false,
  ): Promise<CandidateRecord | undefined> => {
    const focusAfter = headingAfter();
    const changed = await by.send<CandidateRecord>(
      "PATCH",
      `/v1/candidate-records/${record.id}`,
      { body, mediaType: "application/merge-patch+json", changes: on },
    );
    if (changed === undefined) {
      return undefined;
    }
    const { value, tag } = changed;
    say(
      value.pnp_document === null ? words.removed : words.saved,
      isUndo || value.pnp_document === held
        ? undefined
        : () => {
            // The operation shows a refusal, and never rejects.
            void change(removing, { pnp_document: held }, { ...on, tag }, true);
          },
    );
    onChanged(value, tag);
    if (by === removing && value.pnp_document === null) {
      // The button that removed them goes with them.
      focusAfter({ preventScroll: true });
    }
    return value;
  };

  return (
    <section className="staff-form">
      <h2>{words.heading}</h2>
      {said === undefined ? (
        <p>{words.none}</p>
      ) : (
        <>
          <p className="staff-said-needs">{said}</p>
          <p>{words.purpose}</p>
        </>
      )}
      <OtherNeedsNote {...record.other_needs} />
      {isWriter ? (
        <>
          {held === null ? (
            // Why taking the removal back did not succeed, if it did not.
            <RefusalNotice refusal={removing.refusal} />
          ) : (
            <Form
              operation={removing}
              onSubmit={() => {
                // The operation shows a refusal, and never rejects.
                void change(removing, { pnp_document: null });
              }}
            >
              <Button type="submit" variant="text">
                {words.remove}
              </Button>
            </Form>
          )}
          <Details label={words.change} refusal={undefined}>
            <NeedsForm record={record} onChange={change} />
          </Details>
          <Details label={words.document} refusal={undefined}>
            <DocumentForm held={held} onChange={change} />
          </Details>
        </>
      ) : null}
    </section>
  );
}
