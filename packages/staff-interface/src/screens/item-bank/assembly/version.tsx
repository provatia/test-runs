/** The version of an item or a question set that a test takes. */
import type { ReactNode } from "react";

import { Select } from "../../../components/index.ts";
import { itemBankStrings } from "../../../locales/item-bank/strings.ts";

/** The choice of the version, of which one of a single version leaves none. */
export function VersionSelect({
  name,
  latest = 0,
  version,
  errorMessage,
  onChange,
}: {
  /** What the version is of. */
  readonly name: string;
  /** Its latest version, once it is read. */
  readonly latest: number | undefined;
  /** The version taken, or `undefined` for the latest when it is sent. */
  readonly version: number | undefined;
  /** Why it is refused, while it is. */
  readonly errorMessage: string | undefined;
  readonly onChange: (version: number | undefined) => void;
}): ReactNode {
  const { assembly: words } = itemBankStrings.useStrings();
  const count = Math.max(latest, version ?? 0);
  return count < 2 && errorMessage === undefined ? null : (
    <Select<string>
      label={words.versionOf(name)}
      isLabelHidden
      value={version === undefined ? "" : String(version)}
      options={[
        { value: "", label: words.latestVersion },
        ...Array.from({ length: count }, (_, index) => ({
          value: String(count - index),
          label: words.version(count - index),
        })),
      ]}
      onChange={(chosen) => {
        onChange(chosen === "" ? undefined : Number(chosen));
      }}
      {...(errorMessage === undefined ? {} : { errorMessage })}
    />
  );
}
