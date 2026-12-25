/** The least and the greatest of a number, in two fields that are one. */
import type { ReactNode } from "react";

import {
  describedBy,
  FieldNotes,
  useFieldIds,
} from "../../../../components/field-parts.tsx";
import { TextField } from "../../../../components/index.ts";

/** One of the two, with its name. */
interface End {
  readonly label: string;
  readonly value: string;
  readonly onChange: (value: string) => void;
}

/** The fields of `ends`, with what is said of both. */
export function Range({
  id,
  label,
  ends,
  description,
  errorMessage,
}: {
  readonly id: string;
  /** What the number is of, which a screen reader says before each field. */
  readonly label: string;
  readonly ends: readonly End[];
  readonly description: string;
  readonly errorMessage?: string;
}): ReactNode {
  const ids = useFieldIds();
  return (
    <div
      id={id}
      role="group"
      aria-label={label}
      aria-describedby={describedBy(ids, description, errorMessage)}
      className="provatia-field"
    >
      <div className="staff-question-numbers">
        {ends.map((end) => (
          <TextField
            key={end.label}
            inputMode="numeric"
            autoComplete="off"
            {...end}
          />
        ))}
      </div>
      <FieldNotes
        ids={ids}
        description={description}
        errorMessage={errorMessage}
      />
    </div>
  );
}
