/**
 * A date, or a time of the day, that counts once it is entered: as the focus
 * leaves its field, or with Enter. It does not count as it is typed, since
 * 1 January is on the way to 11 November. One that does not exist changes
 * nothing, and the field says so; a form that holds it is not sent.
 */
import { type ReactNode, useState } from "react";

import { DateTimeField } from "../components/index.ts";
import { useStrings } from "../locales/localization.tsx";

/** How a date and a time of the day that exist are given. */
const WHOLE = /^(\d{4}-\d{2}-\d{2}|\d{2}:\d{2})$/;

/** The field. */
export function CommittedField({
  alone,
  label,
  value,
  first = "",
  rule,
  isRequired = false,
  onCommit,
}: {
  readonly alone: "date" | "time";
  readonly label: string;
  /** The one that counts, empty for none. */
  readonly value: string;
  /** The first that may count. */
  readonly first?: string;
  /** What it must be, where that is more than one that exists. */
  readonly rule?: string;
  /** Whether it may not be empty. */
  readonly isRequired?: boolean;
  /** Takes another that counts. */
  readonly onCommit: (value: string) => void;
}): ReactNode {
  const { parts, rules } = useStrings().time;
  const [held, setHeld] = useState(value);
  const [entered, setEntered] = useState(value);
  const [refused, setRefused] = useState<string>();
  const isRefused = entered === refused;
  if (held !== value) {
    setHeld(value);
    // What was refused waits to be corrected, whatever moved the other.
    if (!isRefused) {
      setEntered(value);
    }
  }
  /** Has what is entered count, and says whether it does. */
  const commit = (): boolean => {
    const counts =
      entered === "" ? !isRequired : WHOLE.test(entered) && entered >= first;
    if (!counts) {
      setRefused(entered);
    } else if (entered !== value) {
      onCommit(entered);
    }
    return counts;
  };
  return (
    <div
      data-uncounted={isRefused || undefined}
      onBlur={({ currentTarget, relatedTarget }) => {
        if (!currentTarget.contains(relatedTarget)) {
          commit();
        }
      }}
      onKeyDown={(event) => {
        // A popover is ended by Enter, and stays open to say what is wrong.
        if (event.key === "Enter" && !commit()) {
          event.preventDefault();
        }
      }}
    >
      <DateTimeField
        alone={alone}
        label={label}
        partLabels={parts}
        value={entered}
        onChange={setEntered}
        {...(isRefused ? { errorMessage: rule ?? rules[alone] } : {})}
      />
    </div>
  );
}
