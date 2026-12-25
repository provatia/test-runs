/** The choice of a staff member's roles, each with what it lets them do. */
import type { Role } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { CheckboxGroup } from "../../../components/index.ts";
import { useStrings } from "../../../locales/localization.tsx";
import { settingsStrings } from "../../../locales/settings/strings.ts";

/** The roles, from the one that does the most. */
export const ROLES: readonly Role[] = [
  "administrator",
  "author",
  "coordinator",
  "invigilator",
  "marker",
  "results",
];

/** The field of the roles `value`. */
export function RolesField({
  value,
  onChange,
  errorMessage,
}: {
  readonly value: readonly Role[];
  readonly onChange: (roles: readonly Role[]) => void;
  readonly errorMessage?: string;
}): ReactNode {
  const strings = useStrings();
  const areaStrings = settingsStrings.useStrings();
  return (
    <CheckboxGroup<Role>
      label={areaStrings.staffMembers.roles}
      options={ROLES.map((role) => ({
        value: role,
        label: strings.roleNames[role],
        description: areaStrings.staffMembers.roleDescriptions[role],
      }))}
      value={value}
      onChange={onChange}
      {...(errorMessage === undefined ? {} : { errorMessage })}
    />
  );
}
