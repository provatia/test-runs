/**
 * A candidate: the examinations they took, what they need during one, their
 * photo where the organisation holds photos, their name and reference, and,
 * seldom used, the erasure of their record with every result of theirs.
 */
import type { CandidateRecord, Scope } from "@provatia/platform-client";
import { type ReactNode, useEffect, useState } from "react";

import { useChanging, useLoaded } from "../../api/loading.ts";
import { type Read, useOperation } from "../../api/operation.ts";
import { errorAt, RefusalNotice } from "../../api/refusal.tsx";
import {
  Button,
  FileField,
  headingAfter,
  Popover,
  Portrait,
  TextField,
} from "../../components/index.ts";
import { ConfirmedButton } from "../../forms/confirmed-button.tsx";
import { Form, onceSent, useEntered } from "../../forms/form.tsx";
import { candidatesStrings } from "../../locales/candidates/strings.ts";
import { useStrings } from "../../locales/localization.tsx";
import { ChangesLink, seesChanges } from "../../navigation/changes-link.tsx";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { useNavigate } from "../../navigation/routing.tsx";
import { useToast } from "../../toast.tsx";
import { AccessNeedsSection } from "./access-needs.tsx";
import { CandidateResults } from "./results.tsx";

/** The form that corrects the name and the reference of `record`. */
function DetailsSection({
  record,
  read,
  onChanged,
}: {
  readonly record: CandidateRecord;
  /** What a change of the record is made on. */
  readonly read: Read;
  readonly onChanged: (record: CandidateRecord, tag?: string) => void;
}): ReactNode {
  const strings = useStrings();
  const words = candidatesStrings.useStrings();
  const rules = { ...words.rules, ...strings.problems };
  const say = useToast();
  const saving = useOperation();
  const [name, setName] = useEntered(record.name);
  const [reference, setReference] = useEntered(record.reference);
  const save = async () => {
    const saved = await saving.send<CandidateRecord>(
      "PATCH",
      `/v1/candidate-records/${record.id}`,
      {
        body: {
          ...(name === record.name ? {} : { name }),
          ...(reference === record.reference ? {} : { reference }),
        },
        mediaType: "application/merge-patch+json",
        changes: read,
      },
    );
    if (saved !== undefined) {
      say(strings.saved);
      onChanged(saved.value, saved.tag);
    }
  };
  return (
    <section className="staff-form">
      <h2>{words.detailsHeading}</h2>
      <p>{words.detailsConsequence}</p>
      <Form
        operation={saving}
        rules={rules}
        onSubmit={() => {
          // The operation shows a refusal, and never rejects.
          void save();
        }}
      >
        <TextField
          label={words.name}
          name="name"
          autoComplete="off"
          isRequired
          value={name}
          onChange={setName}
          {...errorAt(saving.refusal, rules, "/name")}
        />
        <TextField
          label={words.reference}
          description={words.referenceDescription}
          name="reference"
          autoComplete="off"
          isRequired
          value={reference}
          onChange={setReference}
          {...errorAt(saving.refusal, rules, "/reference")}
        />
        <Button type="submit">{strings.save}</Button>
      </Form>
    </section>
  );
}

/** The field that names the photo in a refusal of it. */
const PHOTO = "photo";

/**
 * The address of `file` as a data URL, or none without one: the page's
 * content security policy shows images of its own origin and of data URLs
 * alone.
 */
function useFileAddress(file: File | undefined): string | undefined {
  const [address, setAddress] = useState<{
    readonly file: File;
    readonly url: string;
  }>();
  useEffect(() => {
    if (file === undefined) {
      return;
    }
    const reader = new FileReader();
    reader.addEventListener("load", () => {
      if (typeof reader.result === "string") {
        setAddress({ file, url: reader.result });
      }
    });
    reader.readAsDataURL(file);
    return () => {
      reader.abort();
    };
  }, [file]);
  return address !== undefined && address.file === file
    ? address.url
    : undefined;
}

/**
 * Whether `record` holds a photo, and, for a staff member who may change
 * it, the photo chosen, shown before it is stored, and its removal
 * (`specs/platform/candidates` "Photo of a candidate record" and "Removing a
 * photo"). The photo stored is shown only for an entry of the record.
 */
function PhotoSection({
  record,
  isWriter,
  onChanged,
}: {
  readonly record: CandidateRecord;
  readonly isWriter: boolean;
  readonly onChanged: (record: CandidateRecord) => void;
}): ReactNode {
  const strings = useStrings();
  const words = candidatesStrings.useStrings();
  const say = useToast();
  const saving = useOperation();
  const [file, setFile] = useState<File>();
  const preview = useFileAddress(file);
  const rules = { [PHOTO]: words.photoRule, "/file": words.photoRule };

  const store = async () => {
    if (file === undefined) {
      saving.refuse("/file");
      return;
    }
    const stored = await saving.send<CandidateRecord>(
      "PUT",
      `/v1/candidate-records/${record.id}/photo`,
      {
        file: {
          content: file,
          mediaType: file.type === "image/png" ? "image/png" : "image/jpeg",
        },
      },
    );
    if (stored !== undefined) {
      setFile(onceSent<File | undefined>(file, undefined));
      say(words.photoStored);
      onChanged(stored.value);
    }
  };
  const remove = async () => {
    const focusAfter = headingAfter();
    const removed = await saving.send<CandidateRecord>(
      "DELETE",
      `/v1/candidate-records/${record.id}/photo`,
    );
    if (removed !== undefined) {
      say(words.photoRemoved);
      onChanged(removed.value);
      focusAfter({ preventScroll: true });
    }
  };

  return (
    <section className="staff-section">
      <h2>{words.photo}</h2>
      <p>{record.has_photo ? words.photoHeld : words.noPhoto}</p>
      <p>{words.photoShown}</p>
      {isWriter ? (
        <>
          <Form
            operation={saving}
            rules={rules}
            onSubmit={() => {
              // The operation shows a refusal, and never rejects.
              void store();
            }}
          >
            <FileField
              label={words.choosePhoto}
              emptyText={strings.files.none}
              description={words.photoFile}
              acceptedFileTypes={["image/jpeg", "image/png"]}
              {...(file === undefined ? {} : { fileName: file.name })}
              {...errorAt(saving.refusal, rules, "/file")}
              {...errorAt(saving.refusal, rules, PHOTO)}
              onSelect={setFile}
            />
            {preview === undefined ? null : (
              <Portrait
                src={preview}
                alt={words.photoToStore}
                missingText={words.notAPhoto}
              />
            )}
            <Button type="submit">
              {record.has_photo ? words.replacePhoto : words.storePhoto}
            </Button>
          </Form>
          {record.has_photo ? (
            <div>
              <ConfirmedButton
                label={words.removePhoto}
                variant="text"
                confirmation={{
                  title: words.removePhotoTitle(record.name),
                  consequences: words.removePhotoConsequences,
                }}
                onConfirm={() => {
                  // The operation shows a refusal, and never rejects.
                  void remove();
                }}
              />
            </div>
          ) : null}
        </>
      ) : null}
    </section>
  );
}

/**
 * What is seldom done with `record`: its erasure, confirmed first, and the
 * look at who changed it.
 */
function More({
  record,
  scopes,
}: {
  readonly record: CandidateRecord;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const strings = useStrings();
  const words = candidatesStrings.useStrings();
  const say = useToast();
  const erasing = useOperation();
  const navigate = useNavigate();
  const erase = async () => {
    const erased = await erasing.send<undefined>(
      "DELETE",
      `/v1/candidate-records/${record.id}`,
    );
    if (erased !== undefined) {
      say(words.isErased(record.name));
      navigate("/candidates");
    }
  };
  return (
    <>
      <Popover look="text" label={strings.more}>
        {scopes.includes("records:delete") ? (
          <ConfirmedButton
            label={words.erase}
            variant="text"
            confirmation={{
              title: words.eraseTitle(record.name, record.reference),
              consequences: words.eraseConsequences,
            }}
            onConfirm={() => {
              // The operation shows a refusal, and never rejects.
              void erase();
            }}
          />
        ) : null}
        {seesChanges(scopes) ? <ChangesLink of={record.id} /> : null}
      </Popover>
      <RefusalNotice refusal={erasing.refusal} />
    </>
  );
}

/**
 * The screen of the record `id`, for a staff member with `scopes`, in an
 * organisation that holds its candidates' photos where `arePhotosHeld`.
 */
export function CandidateRecordScreen({
  id,
  scopes,
  arePhotosHeld,
}: {
  readonly id: string;
  readonly scopes: readonly Scope[];
  readonly arePhotosHeld: boolean;
}): ReactNode {
  const strings = useStrings();
  const loaded = useLoaded<CandidateRecord>(`/v1/candidate-records/${id}`);
  const { value: record, read, onChanged } = useChanging(loaded);
  const parent = { to: "/candidates", title: strings.areas.candidates };
  if (record === undefined) {
    return (
      <UnreadPage
        title={parent.title}
        parent={parent}
        refusal={loaded.refusal}
      />
    );
  }
  const isWriter = scopes.includes("candidates:write");
  return (
    <Page
      title={record.name}
      parent={parent}
      lead={<p>{record.reference}</p>}
      actions={
        scopes.includes("records:delete") || seesChanges(scopes) ? (
          <More record={record} scopes={scopes} />
        ) : undefined
      }
    >
      {scopes.includes("results:read") ? <CandidateResults id={id} /> : null}
      <AccessNeedsSection
        record={record}
        read={read}
        isWriter={isWriter}
        onChanged={onChanged}
      />
      {arePhotosHeld ? (
        <PhotoSection
          record={record}
          isWriter={isWriter}
          onChanged={onChanged}
        />
      ) : null}
      {isWriter ? (
        <DetailsSection record={record} read={read} onChanged={onChanged} />
      ) : null}
    </Page>
  );
}
