/**
 * The way to the list under "Candidates", which makes groups, such as classes,
 * from where a screen of an examination says so.
 */
import { type ReactNode, use } from "react";

import { MeContext } from "../../api/staff-session.ts";
import { examinationsStrings } from "../../locales/part-strings.ts";
import { Link } from "../../navigation/routing.tsx";

/** The link, behind `children`, for whoever may enter that list. */
export function WayToGroups({
  children,
}: {
  readonly children?: string;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  return use(MeContext)?.scopes.includes("candidates:write") === true ? (
    <p>
      {children} <Link to="/candidates/import">{words.enterGroups}</Link>
    </p>
  ) : null;
}
