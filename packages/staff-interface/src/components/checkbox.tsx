/**
 * A checkbox of the staff interface: a choice of its own, with its label, its
 * description, and its error.
 */
import type { ReactNode } from "react";

import { Choice } from "./choice.tsx";
import { describedBy, FieldNotes, useFieldIds } from "./field-parts.tsx";

/** The properties of a checkbox. */
export interface CheckboxProps {
  /** The label, the checkbox's accessible name. */
  readonly label: string;
  /**
   * Whether the label is announced and not shown, for a checkbox whose
   * place says what it is of, such as a cell of a table's row.
   */
  readonly isLabelHidden?: boolean;
  /** Whether the checkbox is checked. */
  readonly isSelected: boolean;
  /** What checking or clearing the checkbox does. */
  readonly onChange?: (isSelected: boolean) => void;
  /** What the checkbox is for, shown under it. */
  readonly description?: string;
  /**
   * Why the choice is refused; the checkbox is shown invalid while it is
   * given.
   */
  readonly errorMessage?: string;
  /** Whether the checkbox takes no choice until it is possible. */
  readonly isDisabled?: boolean;
}

/** A checkbox. */
export function Checkbox({
  description,
  errorMessage,
  isDisabled = false,
  onChange,
  ...choice
}: CheckboxProps): ReactNode {
  const ids = useFieldIds();
  return (
    <div className="provatia-field">
      <Choice
        {...choice}
        type="checkbox"
        isInvalid={errorMessage !== undefined}
        isDisabled={isDisabled}
        describedBy={describedBy(ids, description, errorMessage)}
        onChange={(isSelected) => {
          onChange?.(isSelected);
        }}
      />
      <FieldNotes
        ids={ids}
        description={description}
        errorMessage={errorMessage}
      />
    </div>
  );
}
