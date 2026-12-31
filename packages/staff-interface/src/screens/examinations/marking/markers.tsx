/**
 * Who marks an examination: every marker, until an administrator chooses
 * some of them, and administrators in any case
 * (`specs/platform/staff-interface/results` "Page of the markers of an
 * examination").
 */
import type {
  ExaminationInFull,
  MarkersOfExamination,
  PlatformCredential,
  StaffMember,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import {
  actorName,
  staffMemberName,
  useActorNames,
} from "../../../api/actor-names.tsx";
import { useEvery } from "../../../api/lists.ts";
import { useChanging, useLoaded } from "../../../api/loading.ts";
import { type Read, useOperation } from "../../../api/operation.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import {
  Button,
  CheckboxGroup,
  type FieldOption,
  Notice,
} from "../../../components/index.ts";
import { Form, useEntered } from "../../../forms/form.tsx";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { ActionLink, Link } from "../../../navigation/routing.tsx";
import { currentTime } from "../../../time/current.ts";
import { useToast } from "../../../toast.tsx";

/** The path of the choice of the markers of `examination`, in the API. */
function choiceOf(examination: string): string {
  return `/v1/examinations/${examination}/markers`;
}

/** One who marks, or was chosen to and no longer can. */
interface Marker extends FieldOption<string> {
  readonly isMarking: boolean;
  readonly description?: string;
}

/** Whether `credential` still lets a program mark. */
function marks({
  scopes,
  revoked_at: revoked,
  expires_at: expires,
}: PlatformCredential): boolean {
  return (
    scopes.includes("marks:write") &&
    revoked === null &&
    (expires === null || Date.parse(expires) > currentTime())
  );
}

/** The most of those chosen who are named beside the way to choose. */
const NAMED = 10;

/** Who marks the examination `id`, for an administrator, and the way to choose. */
export function WhoMarks({ id }: { readonly id: string }): ReactNode {
  const { actors } = useStrings();
  const { markers: words, absences } = examinationsStrings.useStrings();
  const list = new Intl.ListFormat(useLanguage());
  const names = useActorNames();
  const { value, refusal } = useLoaded<MarkersOfExamination>(choiceOf(id));
  if (value === undefined) {
    return <RefusalNotice refusal={refusal} />;
  }
  const chosen = value.markers
    .slice(0, NAMED)
    .map((marker) => actorName(marker, names, actors) ?? marker);
  const rest = value.markers.length - chosen.length;
  return (
    <p>
      {chosen.length === 0
        ? words.everyMarker
        : words.markedBy(
            list.format(rest > 0 ? [...chosen, absences.others(rest)] : chosen),
          )}{" "}
      <Link to={`/examinations/${id}/markers`}>{words.choose}</Link>
    </p>
  );
}

/** The form that chooses among `markers` those of the examination `id`. */
function ChoiceForm({
  id,
  markers,
  held,
  read,
  onChanged,
}: {
  readonly id: string;
  readonly markers: readonly Marker[];
  /** Those chosen, in the order of `markers`. */
  readonly held: readonly string[];
  /** What a choice is made on. */
  readonly read: Read;
  readonly onChanged: (choice: MarkersOfExamination, tag?: string) => void;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().markers;
  const language = useLanguage();
  const say = useToast();
  const saving = useOperation();
  const labels = (ids: readonly string[]) =>
    new Intl.ListFormat(language).format(
      markers
        .filter(({ value }) => ids.includes(value))
        .map(({ label }) => label),
    );
  const [chosen, setChosen, changed] = useEntered(held, labels);
  const save = async () => {
    const saved = await saving.send<MarkersOfExamination>("PUT", choiceOf(id), {
      body: { markers: chosen },
      changes: read,
    });
    if (saved !== undefined) {
      onChanged(saved.value, saved.tag);
      say(strings.saved);
    }
  };
  return (
    <Form operation={saving} onSubmit={save}>
      {chosen.length === 0 ||
      markers.some(
        ({ value, isMarking }) => isMarking && chosen.includes(value),
      ) ? null : (
        <Notice>{words.nobodyCan}</Notice>
      )}
      <CheckboxGroup
        label={words.who}
        description={words.marksStay}
        options={markers}
        value={chosen}
        onChange={setChosen}
        {...(changed === undefined ? {} : { errorMessage: changed })}
      />
      <Button variant="primary" type="submit">
        {strings.save}
      </Button>
    </Form>
  );
}

/** The screen that chooses who marks the examination `id`. */
export function MarkersScreen({ id }: { readonly id: string }): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().markers;
  const { compare } = new Intl.Collator(useLanguage());
  const examination = useLoaded<ExaminationInFull>(`/v1/examinations/${id}`);
  const loaded = useLoaded<MarkersOfExamination>(choiceOf(id));
  const { value: choice, read, onChanged } = useChanging(loaded);
  const members = useEvery<StaffMember>("/v1/staff-members");
  const credentials = useEvery<PlatformCredential>("/v1/platform-credentials");
  const parent = {
    to: `/examinations/${id}`,
    title: examination.value?.title ?? strings.areas.examinations,
  };
  if (
    examination.value === undefined ||
    choice === undefined ||
    !members.isRead ||
    !credentials.isRead
  ) {
    return (
      <UnreadPage
        title={words.title}
        parent={parent}
        refusal={
          examination.refusal ??
          loaded.refusal ??
          members.refusal ??
          credentials.refusal
        }
      />
    );
  }
  const listed: readonly Marker[] = [
    ...members.entries
      .map((member) => ({
        value: member.id,
        label: staffMemberName(member, strings),
        isMarking: member.active && member.roles.includes("marker"),
      }))
      .toSorted((one, other) => compare(one.label, other.label)),
    ...credentials.entries
      .map((credential) => ({
        value: credential.id,
        label: words.program(credential.name),
        isMarking: marks(credential),
      }))
      .toSorted((one, other) => compare(one.label, other.label)),
  ];
  // Whoever was chosen and can mark no more is shown, to be left out.
  const markers = listed
    .filter(
      ({ value, isMarking }) => isMarking || choice.markers.includes(value),
    )
    .map((marker) =>
      marker.isMarking ? marker : { ...marker, description: words.cannot },
    );
  return (
    <Page title={words.title} parent={parent} lead={<p>{words.explanation}</p>}>
      {markers.length === 0 ? (
        <section className="staff-section">
          <p>{words.none}</p>
          <ActionLink to="/settings/staff-members" variant="primary">
            {words.toStaff}
          </ActionLink>
        </section>
      ) : (
        <ChoiceForm
          id={id}
          markers={markers}
          held={markers
            .map(({ value }) => value)
            .filter((value) => choice.markers.includes(value))}
          read={{
            tag: read.tag,
            renew: () => {
              // A colleague may have chosen somebody whom they just added.
              members.reload();
              credentials.reload();
              return read.renew();
            },
          }}
          onChanged={onChanged}
        />
      )}
    </Page>
  );
}
