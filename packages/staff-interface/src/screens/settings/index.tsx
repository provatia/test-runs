/**
 * The settings area, an administrator's: who works here, which systems act
 * here, who did what, and how long closed examinations and candidates'
 * photos are kept.
 */
import type { ReactNode } from "react";

import { Row, Rows } from "../../components/index.ts";
import { useStrings } from "../../locales/localization.tsx";
import {
  accountStrings,
  examinationsStrings,
  settingsStrings,
} from "../../locales/part-strings.ts";
import { Page } from "../../navigation/page.tsx";
import { part } from "../../navigation/parts.tsx";
import { Link } from "../../navigation/routing.tsx";
import type { PathsOf, Screens } from "../screens.ts";
import { ClosedExaminationSettings } from "./closed-examinations.tsx";
import { PhotoSettings } from "./photos.tsx";
import { PlatformCredentialScreen } from "./platform-credentials/credential.tsx";
import { IssuePlatformCredential } from "./platform-credentials/issue.tsx";
import { PlatformCredentials } from "./platform-credentials/list.tsx";
import { AddStaffMember } from "./staff-members/add.tsx";
import { ImportStaffMembers } from "./staff-members/import.tsx";
import { StaffMembers } from "./staff-members/list.tsx";
import { StaffMemberScreen } from "./staff-members/staff-member.tsx";

/** The audit trail, which names what changed as an examination's settings do. */
const AuditTrail = part(async (language) => {
  const [{ AuditTrail: Loaded }] = await Promise.all([
    import("./audit-trail.tsx"),
    examinationsStrings.load(language),
  ]);
  return Loaded;
});

/** The area's own screen: the way to each of its parts. */
function Settings(): ReactNode {
  const strings = useStrings();
  const areaStrings = settingsStrings.useStrings();
  const { account } = accountStrings.useStrings();
  const places = [
    {
      to: "/settings/staff-members",
      title: areaStrings.staffMembers.title,
      note: areaStrings.staffMembers.purpose,
    },
    {
      to: "/settings/platform-credentials",
      title: areaStrings.platformCredentials.title,
      note: areaStrings.platformCredentials.purpose,
    },
    {
      to: "/settings/audit-trail",
      title: areaStrings.auditTrail.title,
      note: areaStrings.auditTrail.purpose,
    },
    {
      to: "/settings/closed-examinations",
      title: areaStrings.closedExaminations.title,
      note: areaStrings.closedExaminations.purpose,
    },
    {
      to: "/settings/photos",
      title: areaStrings.photos.title,
      note: areaStrings.photos.purpose,
    },
    {
      to: "/account",
      title: account.title,
      note: account.purpose,
    },
  ];
  return (
    <Page title={strings.areas.settings}>
      <Rows
        label={strings.areas.settings}
        rows={places}
        rowKey={({ to }) => to}
      >
        {({ to, title, note }) => (
          <Row title={<Link to={to}>{title}</Link>}>{note}</Row>
        )}
      </Rows>
    </Page>
  );
}

export const settingsScreens: Screens<PathsOf<"/settings">> = {
  "/settings": () => <Settings />,
  "/settings/staff-members": () => <StaffMembers />,
  "/settings/staff-members/new": () => <AddStaffMember />,
  "/settings/staff-members/import": () => <ImportStaffMembers />,
  "/settings/staff-members/:member": ({ member }, me, onMeChanged) => (
    <StaffMemberScreen id={member} me={me} onMeChanged={onMeChanged} />
  ),
  "/settings/platform-credentials": () => <PlatformCredentials />,
  "/settings/platform-credentials/new": () => <IssuePlatformCredential />,
  "/settings/platform-credentials/:credential": ({ credential }) => (
    <PlatformCredentialScreen id={credential} />
  ),
  "/settings/audit-trail": () => <AuditTrail />,
  "/settings/closed-examinations": () => <ClosedExaminationSettings />,
  "/settings/photos": (_, me, onMeChanged) => (
    <PhotoSettings me={me} onMeChanged={onMeChanged} />
  ),
};
