/**
 * A link or a secret the API discloses once, to be copied and handed on.
 * Only the screen that asked for it holds it, so it is gone once that
 * screen is left (`specs/platform/staff-interface/settings` "Secrets are shown
 * once").
 */
import type { ReactNode } from "react";

import { CopyField } from "../../components/index.ts";
import { useStrings } from "../../locales/localization.tsx";

/** The link or the secret `value`, called `label`. */
export function ShownOnce({
  kind,
  label,
  value,
}: {
  readonly kind: "link" | "secret";
  readonly label: string;
  readonly value: string;
}): ReactNode {
  const { handover } = useStrings();
  return (
    <CopyField
      label={label}
      value={value}
      copyLabel={kind === "link" ? handover.copyLink : handover.copySecret}
      copiedText={handover.copied}
      notCopiedText={handover.notCopied}
      description={handover.shownOnce}
    />
  );
}
