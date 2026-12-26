/** The choice of a staff member's roles, each with what it lets them do. */
import type { Role } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { CheckboxGroup } from "../../../components/index.ts";
import { useStrings } from "../../../locales/localization.tsx";
import { settingsStrings } from "../../../locales/part-strings.ts";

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
  const { roleNames } = useStrings();
  const { roles, roleDescriptions } = settingsStrings.useStrings().staffMembers;
  return (
    <CheckboxGroup<Role>
      label={roles}
      options={(Object.keys(roleDescriptions) as Role[]).map((role) => ({
        value: role,
        label: roleNames[role],
        description: roleDescriptions[role],
      }))}
      value={value}
      onChange={onChange}
      {...(errorMessage === undefined ? {} : { errorMessage })}
    />
  );
}
