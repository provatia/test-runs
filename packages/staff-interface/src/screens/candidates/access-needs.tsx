/**
 * The access needs of a candidate record: said in one line, stated in a
 * form, and taken as a PNP document from another system.
 */
import type {
  AdditionalTimeOfEntry,
  CandidateRecord,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useEvery } from "../../api/lists.ts";
import { mergePatch } from "../../api/merge-patch.ts";
import {
  type Operation,
  type Read,
  useOperation,
} from "../../api/operation.ts";
import { errorAt, RefusalNotice, RefusedGroup } from "../../api/refusal.tsx";
import { Button, FileField, Row, Rows } from "../../components/index.ts";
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
import { Details, Form, useEntered } from "../../forms/form.tsx";
import { onceSent } from "../../forms/once-sent.ts";
import { headingAfter } from "../../heading.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import { accessNeedsStrings } from "../../locales/part-strings.ts";
import { Link } from "../../navigation/routing.tsx";
import { shownAt, shownMinutes } from "../../time/shown.ts";
import { MINUTE_SECONDS } from "../../time/units.ts";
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

function NeedsForm({
  record,
  onChange,
}: {
  readonly record: CandidateRecord;
  readonly onChange: ChangeNeeds;
}): ReactNode {
  const words = accessNeedsStrings.useStrings();
  const saving = useOperation();
  const [entered, setEntered, changed] = useEntered(
    enteredNeeds(record.access_needs),
  );
  const save = async () => {
    const saved = await onChange(saving, {
      access_needs: mergePatch(record.access_needs, statedNeeds(entered)),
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
      onSubmit={save}
    >
      <NeedFields
        value={entered}
        refusal={saving.refusal}
        pointer={NEEDS}
        onChange={setEntered}
      />
      {changed === undefined ? null : (
        <RefusedGroup>
          <p>{changed}</p>
        </RefusedGroup>
      )}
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
      <Form operation={saving} rules={rules} onSubmit={save}>
        {violations.length === 0 ? null : (
          <>
            <p>{strings.diagnostics.purpose}</p>
            <ul className="staff-notes">
              {violations.map(({ detail, place }) => (
                <li key={`${place} ${detail}`}>
                  <span lang="en">{detail}</span> <span>{place}</span>
                </li>
              ))}
            </ul>
          </>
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

/**
 * The examinations not started, of `times`, that give the candidate a time of
 * their own, which counts there in place of what the needs add, and those
 * whose end may cut the needs short.
 */
function InExaminations({
  times,
}: {
  readonly times: readonly AdditionalTimeOfEntry[];
}): ReactNode {
  const words = accessNeedsStrings.useStrings();
  const language = useLanguage();
  const list = new Intl.ListFormat(language);
  const own = times.filter(
    ({ additional_seconds }) => Object.keys(additional_seconds).length > 0,
  );
  const ends = times.filter(({ cut_short_at }) => cut_short_at !== undefined);
  return (
    <>
      {own.length === 0 ? null : (
        <>
          <p>{words.ownTimes}</p>
          <Rows label={words.ownTimes} rows={own} rowKey={({ entry }) => entry}>
            {({
              examination,
              examination_title,
              entry,
              additional_seconds,
            }) => (
              <Row
                title={
                  <Link to={`/examinations/${examination}/candidates/${entry}`}>
                    {examination_title}
                  </Link>
                }
              >
                {list.format(
                  Object.values(additional_seconds).map((seconds) =>
                    shownMinutes(seconds / MINUTE_SECONDS, language),
                  ),
                )}
              </Row>
            )}
          </Rows>
        </>
      )}
      {ends.length === 0 ? null : (
        <>
          <p>{words.earlyEnds}</p>
          <Rows
            label={words.earlyEnds}
            rows={ends}
            rowKey={({ entry }) => entry}
          >
            {({ examination, examination_title, cut_short_at: end = "" }) => (
              <Row
                title={
                  <Link to={`/examinations/${examination}`}>
                    {examination_title}
                  </Link>
                }
              >
                {words.everyoneStops(shownAt(end, language))}
              </Row>
            )}
          </Rows>
        </>
      )}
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
  const times = useEvery<AdditionalTimeOfEntry>(
    `/v1/candidate-records/${record.id}/additional-times`,
  );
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
        : () => change(removing, { pnp_document: held }, { ...on, tag }, true),
    );
    onChanged(value, tag);
    times.reload();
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
      <RefusalNotice refusal={times.refusal} />
      <InExaminations times={times.entries} />
      {isWriter ? (
        <>
          {held === null ? (
            // Why taking the removal back did not succeed, if it did not.
            <RefusalNotice refusal={removing.refusal} />
          ) : (
            <Form
              operation={removing}
              onSubmit={() => change(removing, { pnp_document: null })}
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
