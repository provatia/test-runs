/**
 * Adding a staff member: their email address, name, and roles, and then
 * the invitation link that their creation discloses once.
 */
import type { InvitedStaffMember, Role } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import {
  staffMemberName,
  useRenewActorNames,
} from "../../../api/actor-names.tsx";
import { useOperation } from "../../../api/operation.ts";
import { errorAt } from "../../../api/refusal.tsx";
import {
  Button,
  focusHeading,
  Notice,
  TextField,
} from "../../../components/index.ts";
import { Form } from "../../../forms/form.tsx";
import { shownMoment } from "../../../language/time.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { settingsStrings } from "../../../locales/settings/strings.ts";
import { Page } from "../../../navigation/page.tsx";
import { ShownOnce } from "../shown-once.tsx";
import { RolesField } from "./roles-field.tsx";

/** The form; `onAdded` is given the staff member it creates. */
function AddForm({
  onAdded,
}: {
  readonly onAdded: (invited: InvitedStaffMember) => void;
}): ReactNode {
  const strings = useStrings();
  const areaStrings = settingsStrings.useStrings();
  const adding = useOperation();
  const renewNames = useRenewActorNames();
  const [emailAddress, setEmailAddress] = useState("");
  const [name, setName] = useState("");
  const [roles, setRoles] = useState<readonly Role[]>([]);
  const rules = { ...areaStrings.staffMembers.rules, ...strings.problems };

  const add = async () => {
    const added = await adding.send<InvitedStaffMember>(
      "POST",
      "/v1/staff-members",
      {
        body: { email_address: emailAddress, display_name: name, roles },
        act: areaStrings.staffMembers.addTitle(name),
      },
    );
    if (added !== undefined) {
      renewNames();
      onAdded(added.value);
    }
  };

  return (
    <Form
      operation={adding}
      rules={rules}
      onSubmit={() => {
        // The operation shows a refusal, and never rejects.
        void add();
      }}
    >
      <TextField
        label={areaStrings.staffMembers.name}
        name="display_name"
        autoComplete="off"
        isRequired
        value={name}
        onChange={setName}
        {...errorAt(adding.refusal, rules, "/display_name")}
      />
      <TextField
        label={areaStrings.staffMembers.emailAddress}
        type="email"
        name="email_address"
        autoComplete="off"
        inputMode="email"
        isRequired
        value={emailAddress}
        onChange={setEmailAddress}
        {...errorAt(adding.refusal, rules, "/email_address")}
      />
      <RolesField
        value={roles}
        onChange={setRoles}
        {...errorAt(adding.refusal, rules, "/roles")}
      />
      <Button variant="primary" type="submit">
        {areaStrings.staffMembers.submit}
      </Button>
    </Form>
  );
}

/** The screen that adds a staff member. */
export function AddStaffMember(): ReactNode {
  const strings = useStrings();
  const areaStrings = settingsStrings.useStrings();
  const language = useLanguage();
  const [invited, setInvited] = useState<InvitedStaffMember>();
  const parent = {
    to: "/settings/staff-members",
    title: areaStrings.staffMembers.title,
  };
  if (invited === undefined) {
    return (
      <Page key="form" title={areaStrings.staffMembers.add} parent={parent}>
        <AddForm
          onAdded={(added) => {
            setInvited(added);
            focusHeading();
          }}
        />
      </Page>
    );
  }
  const { staff_member: member, invitation_link: link } = invited;
  return (
    <Page
      key="added"
      title={areaStrings.staffMembers.addedTitle(
        staffMemberName(member, strings),
      )}
      parent={parent}
    >
      <div className="staff-form">
        {link == null || member.sign_in_link === null ? (
          <Notice tone="error">
            {areaStrings.staffMembers.invitationLost}
          </Notice>
        ) : (
          <>
            <p>
              {areaStrings.staffMembers.invitationInstructions(
                shownMoment(member.sign_in_link.expires_at, language),
              )}
            </p>
            <ShownOnce
              kind="link"
              label={areaStrings.staffMembers.invitationLink}
              value={link}
            />
          </>
        )}
        <Button
          onPress={() => {
            setInvited(undefined);
            focusHeading();
          }}
        >
          {areaStrings.staffMembers.addAnother}
        </Button>
      </div>
    </Page>
  );
}
