/** How many of its items a section or a question set gives, and in what order. */
import type { ReactNode } from "react";

import { Checkbox, TextField } from "../../../components/index.ts";
import { itemBankStrings } from "../../../locales/item-bank/strings.ts";
import type { DraftSection } from "./draft.ts";

/** The choice of what `section` gives. */
export function GivenFields({
  section,
  name,
  rule,
  members,
  onChange,
}: {
  readonly section: Pick<DraftSection, "select" | "isShuffled">;
  /** What the name of its field ends with. */
  readonly name: string;
  /** What it says of a number that is refused. */
  readonly rule: string;
  /** The members of it that the last refusal names. */
  readonly members: readonly string[];
  readonly onChange: (
    settings: Partial<Pick<DraftSection, "select" | "isShuffled">>,
  ) => void;
}): ReactNode {
  const { assembly: words } = itemBankStrings.useStrings();
  return (
    <>
      <Checkbox
        label={words.shuffle}
        isSelected={section.isShuffled}
        onChange={(isShuffled) => {
          onChange({ isShuffled });
        }}
      />
      <TextField
        label={words.select}
        description={words.selectDescription}
        name={`select-${name}`}
        inputMode="numeric"
        autoComplete="off"
        value={section.select}
        onChange={(select) => {
          onChange({ select });
        }}
        {...(members.includes("select") ? { errorMessage: rule } : {})}
      />
    </>
  );
}
