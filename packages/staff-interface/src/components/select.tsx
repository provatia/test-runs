/**
 * A select of the staff interface: a native `select`.
 */
import "@provatia/tokens/parts/select.css";
import type { ReactNode } from "react";

import type { Act } from "./act.ts";
import { type FieldOption, spokenIn } from "./field-option.ts";
import { describedBy, FieldNotes, useFieldIds } from "./field-parts.tsx";

/** The properties of a select. */
export interface SelectProps<Value extends string> {
  /** The label, the select's accessible name. */
  readonly label: string;
  /**
   * Whether the label is announced and not shown, for a select whose place
   * says what it is of, such as an entry of a list.
   */
  readonly isLabelHidden?: boolean;
  /** The choices, in the order shown. */
  readonly options: readonly FieldOption<Value>[];
  /** The value chosen. */
  readonly value: Value;
  /** What a choice does. */
  readonly onChange?: Act<[value: Value]>;
  /** What the select is for, shown under it. */
  readonly description?: string;
  /**
   * Why the choice is refused; the select is shown invalid while it is
   * given.
   */
  readonly errorMessage?: string;
  /** The name the select's value has in its form. */
  readonly name?: string;
  /** Whether the select takes no choice until it is possible. */
  readonly isDisabled?: boolean;
}

/** A select. */
export function Select<Value extends string>({
  label,
  isLabelHidden = false,
  options,
  value,
  onChange,
  description,
  errorMessage,
  name,
  isDisabled = false,
}: SelectProps<Value>): ReactNode {
  const ids = useFieldIds();
  return (
    <div className="provatia-field">
      <label
        className={
          isLabelHidden ? "provatia-visually-hidden" : "provatia-field-label"
        }
        htmlFor={ids.control}
      >
        {label}
      </label>
      <span className="provatia-select">
        <select
          id={ids.control}
          className="provatia-field-control"
          value={value}
          name={name}
          disabled={isDisabled}
          aria-invalid={errorMessage === undefined ? undefined : true}
          aria-describedby={describedBy(ids, description, errorMessage)}
          onChange={(event) => {
            const chosen = options.find(
              (option) => option.value === event.target.value,
            );
            if (chosen !== undefined) {
              onChange?.(chosen.value);
            }
          }}
        >
          {options.map((option) => (
            <option
              key={option.value}
              value={option.value}
              {...spokenIn(option.language)}
            >
              {option.label}
            </option>
          ))}
        </select>
      </span>
      <FieldNotes
        ids={ids}
        description={description}
        errorMessage={errorMessage}
      />
    </div>
  );
}
