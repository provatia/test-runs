/**
 * The way from what a screen shows to who changed it: the audit trail of
 * that resource alone.
 */
import type { Scope } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useStrings } from "../locales/localization.tsx";
import { ActionLink } from "./routing.tsx";

/** Whether a staff member with `scopes` may see who changed something. */
export function seesChanges(scopes: readonly Scope[]): boolean {
  return scopes.includes("audit:read");
}

/** The link to the audit trail of the resource `of`, among what is seldom done. */
export function ChangesLink({ of }: { readonly of: string }): ReactNode {
  const { whoChanged } = useStrings();
  return (
    <ActionLink
      to={`/settings/audit-trail?${new URLSearchParams({ resource: of }).toString()}`}
      variant="text"
    >
      {whoChanged}
    </ActionLink>
  );
}
