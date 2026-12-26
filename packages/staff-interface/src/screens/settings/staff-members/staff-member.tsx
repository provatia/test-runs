/**
 * The screen of a staff member: whether they can sign in, the form that
 * changes their name, email address, and roles, the examinations and rooms
 * they are assigned to, the reset of their sign-in with the link it
 * discloses once, their deactivation and activation, and, once they left, the
 * removal of their name and email address, after which nothing is changed.
 */
import type {
  Me,
  ResetStaffMember,
  Role,
  StaffMember,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { renewActorNames, staffMemberName } from "../../../api/actor-names.tsx";
import { request } from "../../../api/api.ts";
import { useChanging, useLoaded } from "../../../api/loading.ts";
import { type Read, useOperation } from "../../../api/operation.ts";
import { errorAt, RefusalNotice } from "../../../api/refusal.tsx";
import {
  Button,
  Notice,
  Popover,
  TextField,
} from "../../../components/index.ts";
import { ConfirmedButton } from "../../../forms/confirmed-button.tsx";
import { Form, useEntered } from "../../../forms/form.tsx";
import { headingAfter } from "../../../heading.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { settingsStrings } from "../../../locales/part-strings.ts";
import { ChangesLink } from "../../../navigation/changes-link.tsx";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { ActionLink } from "../../../navigation/routing.tsx";
import { shownMoment } from "../../../time/shown.ts";
import { useToast } from "../../../toast.tsx";
import { ShownOnce } from "../shown-once.tsx";
import { AssignmentsSection } from "./assignments.tsx";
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
  const [name, setName, changedName] = useEntered(member.display_name);
  const [address, setAddress, changedAddress] = useEntered(
    member.email_address,
  );
  const [roles, setRoles, changedRoles] = useEntered<readonly Role[]>(
    member.roles,
    (held) => held.map((role) => strings.roleNames[role]).join(", "),
  );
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
      renewActorNames();
      onChanged(saved.value, saved.tag);
    }
  };

  return (
    <section className="staff-form">
      <h2>{areaStrings.staffMembers.detailsHeading}</h2>
      <Form operation={saving} rules={rules} onSubmit={save}>
        <TextField
          label={areaStrings.staffMembers.name}
          name="display_name"
          autoComplete="off"
          isRequired
          value={name}
          onChange={setName}
          {...errorAt(saving.refusal, rules, "/display_name", changedName)}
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
          {...errorAt(saving.refusal, rules, "/email_address", changedAddress)}
        />
        <RolesField
          value={roles}
          onChange={setRoles}
          {...errorAt(saving.refusal, rules, "/roles", changedRoles)}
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
        onConfirm={reset}
      />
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
  const { activateTitle, deactivateTitle } = areaStrings.staffMembers;
  const say = useToast();
  const changing = useOperation();

  const change = async (action: "activation" | "deactivation") => {
    const title = action === "activation" ? activateTitle : deactivateTitle;
    const changed = await changing.send<StaffMember>(
      "POST",
      `/v1/staff-members/${member.id}/${action}`,
      { isAnew: true, act: title(member.display_name) },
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
      renewActorNames();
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
                title: deactivateTitle(member.display_name),
                consequences: areaStrings.staffMembers.deactivateConsequences,
              },
            }
          : {})}
        onConfirm={() => change(member.active ? "deactivation" : "activation")}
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
            onConfirm={removeName}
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
