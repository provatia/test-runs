/**
 * The screen of a staff member: whether they can sign in, the form that
 * changes their name, email address, and roles, the examinations and rooms
 * they are assigned to, the reset of their sign-in with the link it
 * discloses once, their deactivation and activation, and, once they left, the
 * removal of their name and email address, after which nothing is changed.
 */
import type {
  Assignment,
  ExaminationInFull,
  ListedExamination,
  Me,
  ResetStaffMember,
  Role,
  StaffMember,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import {
  staffMemberName,
  useRenewActorNames,
} from "../../../api/actor-names.tsx";
import { request } from "../../../api/api.ts";
import { useChanging, useEvery, useLoaded } from "../../../api/loading.ts";
import { type Read, useOperation } from "../../../api/operation.ts";
import { errorAt, RefusalNotice } from "../../../api/refusal.tsx";
import {
  Button,
  headingAfter,
  Notice,
  Popover,
  Row,
  Rows,
  Select,
  TextField,
} from "../../../components/index.ts";
import { ConfirmedButton } from "../../../forms/confirmed-button.tsx";
import { Form, onceSent, useEntered } from "../../../forms/form.tsx";
import { shownMoment, shownTime } from "../../../language/time.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { settingsStrings } from "../../../locales/settings/strings.ts";
import { ChangesLink } from "../../../navigation/changes-link.tsx";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { ActionLink } from "../../../navigation/routing.tsx";
import { examinationChoice } from "../../../shown/examination-choice.ts";
import { useToast } from "../../../toast.tsx";
import { ShownOnce } from "../shown-once.tsx";
import { signInState } from "./list.tsx";
import { RolesField } from "./roles-field.tsx";

/** A staff member whose name and email address are not removed. */
type NamedMember = StaffMember & {
  readonly display_name: string;
  readonly email_address: string;
};

/** Whether the name and the email address of `member` are not removed. */
function hasName(member: StaffMember): member is NamedMember {
  return member.display_name !== null && member.email_address !== null;
}

/** What a section does with the staff member an operation answers with. */
interface SectionProps {
  readonly member: NamedMember;
  /** What a change of the staff member is made on. */
  readonly read: Read;
  readonly onChanged: (member: StaffMember, tag?: string) => void;
}

/**
 * The form that changes the name, the email address, and the roles, each
 * alone where the others are left as they were.
 */
function DetailsForm({ member, read, onChanged }: SectionProps): ReactNode {
  const strings = useStrings();
  const areaStrings = settingsStrings.useStrings();
  const say = useToast();
  const saving = useOperation();
  const renewNames = useRenewActorNames();
  const [name, setName] = useEntered(member.display_name);
  const [address, setAddress] = useEntered(member.email_address);
  const [roles, setRoles] = useEntered<readonly Role[]>(member.roles);
  const rules = { ...areaStrings.staffMembers.rules, ...strings.problems };
  const isSameRoles =
    roles.length === member.roles.length &&
    roles.every((role) => member.roles.includes(role));

  const save = async () => {
    const saved = await saving.send<StaffMember>(
      "PATCH",
      `/v1/staff-members/${member.id}`,
      {
        body: {
          ...(name === member.display_name ? {} : { display_name: name }),
          ...(address === member.email_address
            ? {}
            : { email_address: address }),
          ...(isSameRoles ? {} : { roles }),
        },
        mediaType: "application/merge-patch+json",
        changes: read,
        act: areaStrings.staffMembers.changeTitle(member.display_name),
      },
    );
    if (saved !== undefined) {
      say(strings.saved);
      renewNames();
      onChanged(saved.value, saved.tag);
    }
  };

  return (
    <section className="staff-form">
      <h2>{areaStrings.staffMembers.detailsHeading}</h2>
      <Form
        operation={saving}
        rules={rules}
        onSubmit={() => {
          // The operation shows a refusal, and never rejects.
          void save();
        }}
      >
        <TextField
          label={areaStrings.staffMembers.name}
          name="display_name"
          autoComplete="off"
          isRequired
          value={name}
          onChange={setName}
          {...errorAt(saving.refusal, rules, "/display_name")}
        />
        <TextField
          label={areaStrings.staffMembers.emailAddress}
          description={areaStrings.staffMembers.addressConsequence}
          type="email"
          name="email_address"
          autoComplete="off"
          isRequired
          value={address}
          onChange={setAddress}
          {...errorAt(saving.refusal, rules, "/email_address")}
        />
        <RolesField
          value={roles}
          onChange={setRoles}
          {...errorAt(saving.refusal, rules, "/roles")}
        />
        <Button type="submit">{strings.save}</Button>
      </Form>
    </section>
  );
}

/** The reset of the sign-in, confirmed first, and its link. */
function SignInSection({ member, onChanged }: SectionProps): ReactNode {
  const areaStrings = settingsStrings.useStrings();
  const language = useLanguage();
  const resetting = useOperation();
  const [done, setDone] = useState<ResetStaffMember>();

  const reset = async () => {
    const answer = await resetting.send<ResetStaffMember>(
      "POST",
      `/v1/staff-members/${member.id}/reset`,
      { act: areaStrings.staffMembers.resetTitle(member.display_name) },
    );
    if (answer !== undefined) {
      setDone(answer.value);
      onChanged(answer.value.staff_member);
    }
  };

  const expiry = done?.staff_member.sign_in_link?.expires_at;
  return (
    <section className="staff-form">
      <h2>{areaStrings.staffMembers.signInHeading}</h2>
      <RefusalNotice
        refusal={resetting.refusal}
        rules={areaStrings.staffMembers.rules}
      />
      {done === undefined ? (
        <p>{areaStrings.staffMembers.resetExplanation}</p>
      ) : done.reset_link === undefined || expiry === undefined ? (
        <Notice tone="error">{areaStrings.staffMembers.resetLost}</Notice>
      ) : (
        <>
          <Notice>
            {areaStrings.staffMembers.resetInstructions(
              shownMoment(expiry, language),
            )}
          </Notice>
          <ShownOnce
            kind="link"
            label={areaStrings.staffMembers.resetLink}
            value={done.reset_link}
          />
        </>
      )}
      <ConfirmedButton
        label={areaStrings.staffMembers.reset}
        confirmation={{
          title: areaStrings.staffMembers.resetTitle(member.display_name),
          consequences: areaStrings.staffMembers.resetConsequences,
        }}
        onConfirm={() => {
          // The operation shows a refusal, and never rejects.
          void reset();
        }}
      />
    </section>
  );
}

/**
 * The row of `assignment`, named by its examination's title: of `titles`,
 * or, for a closed examination, read alone.
 */
function AssignmentRow({
  assignment,
  known,
  onUnassign,
}: {
  readonly assignment: Assignment;
  /** The examinations read already, each by its identifier. */
  readonly known: ReadonlyMap<string, ListedExamination>;
  readonly onUnassign: () => void;
}): ReactNode {
  const words = settingsStrings.useStrings().staffMembers;
  const { examination: id, room } = assignment;
  const language = useLanguage();
  const listed = known.get(id);
  const { value } = useLoaded<ExaminationInFull>(
    listed === undefined ? `/v1/examinations/${id}` : undefined,
    { isAside: true },
  );
  const examination = listed ?? value;
  const opens = examination && shownTime(examination.opens_at, language);
  const named = words.assignment(
    examination?.title ?? id,
    room ?? words.everyRoom,
  );
  return (
    <Row
      title={named}
      actions={
        <Button
          variant="text"
          label={words.unassignOf(
            opens === undefined ? named : `${named}, ${opens}`,
          )}
          onPress={onUnassign}
        >
          {words.unassign}
        </Button>
      }
    >
      {opens}
    </Row>
  );
}

/** The choice of a room that none of the entries has yet. */
const OTHER_ROOM = "other";

/** The room of an assignment of which none is chosen. */
const NO_ROOM = { room: "", isOther: false };

/** What stands before a room among the choices, none of which is a room. */
const ROOM = "room ";

/**
 * The room of an assignment, of those the entries of `examination` have, or
 * another typed, while `isOther`; typed alone while they have none. It comes
 * once they are read, or refused, so that no field goes while it is typed in.
 */
function RoomField({
  examination,
  room,
  isOther,
  onChange,
  errorMessage,
}: {
  readonly examination: string;
  readonly room: string;
  readonly isOther: boolean;
  readonly onChange: (room: string, isOther: boolean) => void;
  readonly errorMessage?: string;
}): ReactNode {
  const words = settingsStrings.useStrings().staffMembers;
  const { value, refusal } = useLoaded<ExaminationInFull>(
    examination === "" ? undefined : `/v1/examinations/${examination}`,
    { isAside: true },
  );
  if (value === undefined && refusal === undefined) {
    return null;
  }
  const rooms = value?.rooms ?? [];
  const error = errorMessage === undefined ? {} : { errorMessage };
  if (rooms.length === 0) {
    return (
      <TextField
        label={words.room}
        description={words.roomDescription}
        autoComplete="off"
        value={room}
        onChange={(typed) => {
          onChange(typed, false);
        }}
        {...error}
      />
    );
  }
  return (
    <>
      <Select
        label={words.room}
        options={[
          { value: "", label: words.wholeExamination },
          ...rooms.map((each) => ({ value: ROOM + each, label: each })),
          { value: OTHER_ROOM, label: words.otherRoom },
        ]}
        value={isOther ? OTHER_ROOM : room === "" ? "" : ROOM + room}
        onChange={(chosen) => {
          onChange(
            chosen.startsWith(ROOM) ? chosen.slice(ROOM.length) : "",
            chosen === OTHER_ROOM,
          );
        }}
        {...(isOther ? {} : error)}
      />
      {isOther ? (
        <TextField
          label={words.otherRoom}
          autoComplete="off"
          isRequired
          value={room}
          onChange={(typed) => {
            onChange(typed, true);
          }}
          {...error}
        />
      ) : null}
    </>
  );
}

/**
 * The examinations, or rooms of them, the staff member is assigned to, within
 * which they act where an examination has rooms; an administrator adds and
 * removes them, each change replacing the whole list.
 */
function AssignmentsSection({
  member,
  read,
  onChanged,
}: SectionProps): ReactNode {
  const strings = useStrings();
  const words = settingsStrings.useStrings().staffMembers;
  const say = useToast();
  const saving = useOperation();
  // They may be assigned to those not closed, read by their states, so that
  // the screen does not read every examination the organisation has held.
  const drafts = useEvery<ListedExamination>("/v1/examinations?state=draft");
  const published = useEvery<ListedExamination>(
    "/v1/examinations?state=published",
  );
  const examinations = [...drafts.entries, ...published.entries];
  const [examination, setExamination] = useState("");
  const [assigned, setAssigned] = useState(NO_ROOM);
  const { room, isOther } = assigned;
  // A refusal names the members of the assignment added, which stands last.
  const added = `/assignments/${String(member.assignments.length)}`;
  const rules = {
    [`${added}/examination`]: words.examinationRule,
    [`${added}/room`]: isOther ? words.otherRoomRule : words.roomRule,
  };
  const language = useLanguage();
  const known = new Map(examinations.map((each) => [each.id, each]));

  const save = async (assignments: readonly Assignment[]) => {
    const saved = await saving.send<StaffMember>(
      "PATCH",
      `/v1/staff-members/${member.id}`,
      {
        body: { assignments },
        mediaType: "application/merge-patch+json",
        changes: read,
      },
    );
    if (saved !== undefined) {
      say(strings.saved);
      onChanged(saved.value, saved.tag);
    }
    return saved !== undefined;
  };
  const unassign = async (assignment: Assignment) => {
    const focusAfter = headingAfter();
    if (await save(member.assignments.filter((kept) => kept !== assignment))) {
      focusAfter({ preventScroll: true });
    }
  };
  const assign = async () => {
    if (examination === "") {
      saving.refuse(`${added}/examination`);
      return;
    }
    const given = room.trim();
    // Left empty, it would assign every room.
    if (isOther && given === "") {
      saving.refuse(`${added}/room`);
      return;
    }
    const isAssigned = await save([
      ...member.assignments,
      { examination, room: given === "" ? null : given },
    ]);
    if (isAssigned) {
      setAssigned(onceSent(assigned, NO_ROOM));
    }
  };

  return (
    <section className="staff-form">
      <h2>{words.assignmentsHeading}</h2>
      <p>{words.assignmentsPurpose}</p>
      {member.assignments.length === 0 ? (
        <p>{words.noAssignments}</p>
      ) : (
        <Rows
          label={words.assignmentsHeading}
          rows={member.assignments}
          rowKey={(each) => `${each.examination} ${each.room ?? ""}`}
        >
          {(each) => (
            <AssignmentRow
              assignment={each}
              known={known}
              onUnassign={() => {
                // The operation shows a refusal, and never rejects.
                void unassign(each);
              }}
            />
          )}
        </Rows>
      )}
      <Form
        operation={saving}
        rules={rules}
        onSubmit={() => {
          // The operation shows a refusal, and never rejects.
          void assign();
        }}
      >
        <RefusalNotice refusal={drafts.refusal ?? published.refusal} />
        <Select
          label={words.examination}
          options={[
            { value: "", label: words.chooseExamination },
            ...examinations.map((each) => examinationChoice(each, language)),
          ]}
          value={examination}
          onChange={(chosen) => {
            setExamination(chosen);
            setAssigned(NO_ROOM);
          }}
          {...errorAt(saving.refusal, rules, `${added}/examination`)}
        />
        <RoomField
          key={examination}
          examination={examination}
          room={room}
          isOther={isOther}
          onChange={(entered, isAnother) => {
            setAssigned({ room: entered, isOther: isAnother });
          }}
          {...errorAt(saving.refusal, rules, `${added}/room`)}
        />
        <Button type="submit">{words.assign}</Button>
      </Form>
    </section>
  );
}

/**
 * The deactivation, confirmed first, or the activation, and the removal of the
 * name and the email address of one who is deactivated, confirmed first.
 */
function AccessSection({ member, onChanged }: SectionProps): ReactNode {
  const strings = useStrings();
  const areaStrings = settingsStrings.useStrings();
  const renewNames = useRenewActorNames();
  const say = useToast();
  const changing = useOperation();

  const change = async (action: "activation" | "deactivation") => {
    const changed = await changing.send<StaffMember>(
      "POST",
      `/v1/staff-members/${member.id}/${action}`,
      { isAnew: true },
    );
    if (changed !== undefined) {
      say(
        action === "activation"
          ? areaStrings.staffMembers.activated(member.display_name)
          : areaStrings.staffMembers.deactivated(member.display_name),
      );
      onChanged(changed.value);
    }
  };
  const removeName = async () => {
    const focusAfter = headingAfter();
    const removed = await changing.send<StaffMember>(
      "DELETE",
      `/v1/staff-members/${member.id}/name`,
    );
    if (removed !== undefined) {
      say(areaStrings.staffMembers.nameRemoved);
      renewNames();
      onChanged(removed.value);
      focusAfter();
    }
  };

  return (
    <section className="staff-form">
      <h2>{areaStrings.staffMembers.accessHeading}</h2>
      <RefusalNotice
        refusal={changing.refusal}
        rules={areaStrings.staffMembers.rules}
      />
      <p>
        {member.active
          ? areaStrings.staffMembers.deactivateExplanation
          : areaStrings.staffMembers.activateExplanation}
      </p>
      <ConfirmedButton
        label={
          member.active
            ? areaStrings.staffMembers.deactivate
            : areaStrings.staffMembers.activate
        }
        {...(member.active
          ? {
              confirmation: {
                title: areaStrings.staffMembers.deactivateTitle(
                  member.display_name,
                ),
                consequences: areaStrings.staffMembers.deactivateConsequences,
              },
            }
          : {})}
        onConfirm={() => {
          // The operation shows a refusal, and never rejects.
          void change(member.active ? "deactivation" : "activation");
        }}
      />
      {member.active ? null : (
        <>
          <p>{areaStrings.staffMembers.removeNameExplanation}</p>
          <ConfirmedButton
            label={areaStrings.staffMembers.removeName}
            confirmation={{
              title: areaStrings.staffMembers.removeNameTitle(
                member.display_name,
              ),
              consequences: areaStrings.staffMembers.removeNameConsequences(
                staffMemberName({ ...member, display_name: null }, strings),
              ),
            }}
            onConfirm={() => {
              // The operation shows a refusal, and never rejects.
              void removeName();
            }}
          />
        </>
      )}
    </section>
  );
}

/**
 * The screen of the staff member `id`, shown to `me`, who is given
 * themselves again by `onMeChanged` once they change their own name or roles.
 */
export function StaffMemberScreen({
  id,
  me,
  onMeChanged,
}: {
  readonly id: string;
  readonly me: Me;
  readonly onMeChanged: (me: Me) => void;
}): ReactNode {
  const strings = useStrings();
  const areaStrings = settingsStrings.useStrings();
  const language = useLanguage();
  const loaded = useLoaded<StaffMember>(`/v1/staff-members/${id}`);
  const { value: member, read, onChanged } = useChanging(loaded);
  const parent = {
    to: "/settings/staff-members",
    title: areaStrings.staffMembers.title,
  };
  if (member === undefined) {
    return (
      <UnreadPage
        title={parent.title}
        parent={parent}
        refusal={loaded.refusal}
      />
    );
  }
  return (
    <Page
      title={staffMemberName(member, strings)}
      parent={parent}
      lead={
        <>
          {member.email_address === null ? null : <p>{member.email_address}</p>}
          <p>{signInState(member, areaStrings, language)}</p>
        </>
      }
      actions={
        <Popover look="text" label={strings.more}>
          <ChangesLink of={member.id} />
          <ActionLink
            to={`/settings/audit-trail?actor=${member.id}`}
            variant="text"
          >
            {areaStrings.auditTrail.ofActor}
          </ActionLink>
        </Popover>
      }
    >
      {hasName(member) ? (
        <>
          <DetailsForm
            member={member}
            read={read}
            onChanged={(changed, tag) => {
              onChanged(changed, tag);
              if (id === me.id) {
                // request never rejects. One's scopes follow one's roles.
                void request<Me>("GET", "/v1/me").then((own) => {
                  if (own.ok) {
                    onMeChanged(own.value);
                  }
                });
              }
            }}
          />
          {member.roles.includes("administrator") ? null : (
            <AssignmentsSection
              member={member}
              read={read}
              onChanged={onChanged}
            />
          )}
          {member.active ? (
            <SignInSection member={member} read={read} onChanged={onChanged} />
          ) : null}
          <AccessSection member={member} read={read} onChanged={onChanged} />
        </>
      ) : null}
    </Page>
  );
}
