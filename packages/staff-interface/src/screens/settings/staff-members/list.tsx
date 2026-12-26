/**
 * The staff members of the organisation, found by the start of their name or
 * email address, each a link to their screen.
 */
import type { StaffMember } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { staffMemberName } from "../../../api/actor-names.tsx";
import { usePages } from "../../../api/lists.ts";
import { Row } from "../../../components/index.ts";
import { Listing } from "../../../lists/listing.tsx";
import { SearchField } from "../../../lists/search-field.tsx";
import type { Language } from "../../../locales/locale.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import {
  listEntryStrings,
  type SettingsStrings,
  settingsStrings,
} from "../../../locales/part-strings.ts";
import { useKept } from "../../../navigation/kept.ts";
import { Page } from "../../../navigation/page.tsx";
import { ActionLink, Link } from "../../../navigation/routing.tsx";
import { shownMoment } from "../../../time/shown.ts";

/**
 * Whether `member` can sign in, or what they wait for, or that their name is
 * removed.
 */
export function signInState(
  member: StaffMember,
  strings: SettingsStrings,
  language: Language,
): string {
  if (member.display_name === null) {
    return strings.staffMembers.signInFormer;
  }
  if (!member.active) {
    return strings.staffMembers.signInDeactivated;
  }
  const link = member.sign_in_link;
  if (link !== null) {
    const until = shownMoment(link.expires_at, language);
    return link.kind === "invitation"
      ? strings.staffMembers.signInInvited(until)
      : strings.staffMembers.signInReset(until);
  }
  return member.enrolled
    ? strings.staffMembers.signInReady
    : strings.staffMembers.signInExpired;
}

/** The screen of the list. */
export function StaffMembers(): ReactNode {
  const strings = useStrings();
  const areaStrings = settingsStrings.useStrings();
  const importWords = listEntryStrings.useStrings();
  const language = useLanguage();
  const [sought, setSought] = useKept("sought", "");
  const members = usePages<StaffMember>(
    sought === ""
      ? "/v1/staff-members"
      : `/v1/staff-members?${new URLSearchParams({ starts_with: sought }).toString()}`,
  );
  const { title, startsWith, noMatch } = areaStrings.staffMembers;
  return (
    <Page
      title={title}
      parent={{ to: "/settings", title: strings.areas.settings }}
      actions={
        <>
          <ActionLink to="/settings/staff-members/import">
            {importWords.title}
          </ActionLink>
          <ActionLink to="/settings/staff-members/new" variant="primary">
            {areaStrings.staffMembers.add}
          </ActionLink>
        </>
      }
    >
      <SearchField label={startsWith} sought={sought} onSearch={setSought} />
      <Listing<StaffMember>
        label={title}
        pages={members}
        rowKey={({ id }) => id}
        emptyText={noMatch}
      >
        {(member) => (
          <Row
            title={
              <Link to={`/settings/staff-members/${member.id}`}>
                {staffMemberName(member, strings)}
              </Link>
            }
            value={signInState(member, areaStrings, language)}
          >
            {member.roles.map((role) => strings.roleNames[role]).join(", ")}
            {member.email_address === null ? null : (
              <>
                <br />
                {member.email_address}
              </>
            )}
          </Row>
        )}
      </Listing>
    </Page>
  );
}
