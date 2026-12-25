/**
 * A text field of the staff interface, a native `input` or `textarea`, with
 * its label, its description, and its error.
 */
import type { ReactNode } from "react";

import { describedBy, FieldNotes, useFieldIds } from "./field-parts.tsx";

/** The properties of a text field. */
export interface TextFieldProps {
  /** The label, the field's accessible name. */
  readonly label: string;
  /**
   * Whether the label is announced and not shown, for a field whose place
   * says what it is of, such as an entry of a list.
   */
  readonly isLabelHidden?: boolean;
  /** What the field is for, shown under it. */
  readonly description?: string;
  /** Why the value is refused; the field is shown invalid while it is given. */
  readonly errorMessage?: string;
  /**
   * The kind of text, which the browser offers its input for; `date` for a
   * day, as `2027-01-11`, that the browser's own field takes.
   */
  readonly type?: "text" | "email" | "password" | "search" | "date";
  /**
   * The lines shown of a field whose text may have several, in which Enter
   * breaks the line; a field without them has one.
   */
  readonly lines?: number;
  /** The value, when the field is controlled. */
  readonly value?: string;
  /** The language of the value, where it is not the screen's. */
  readonly lang?: string;
  /** The direction the value is written in, where it is not the screen's. */
  readonly dir?: "ltr" | "rtl";
  /** What a change of the value does. */
  readonly onChange?: (value: string) => void;
  /** The name the field's value has in its form. */
  readonly name?: string;
  /** What the browser may fill the field with, as `autocomplete` names it. */
  readonly autoComplete?: string;
  /** Values the browser offers as the field is typed in, any other taken too. */
  readonly suggestions?: readonly string[];
  /** The keyboard a touch screen offers, such as `numeric` for a code. */
  readonly inputMode?: "text" | "email" | "numeric" | "decimal";
  /** Whether a value is required. */
  readonly isRequired?: boolean;
  /** Whether the field takes no value until it is possible. */
  readonly isDisabled?: boolean;
}

/** A text field. */
export function TextField({
  label,
  isLabelHidden = false,
  description,
  errorMessage,
  type = "text",
  lines,
  value,
  lang,
  dir,
  onChange,
  name,
  autoComplete,
  suggestions,
  inputMode,
  isRequired = false,
  isDisabled = false,
}: TextFieldProps): ReactNode {
  const ids = useFieldIds();
  const control = {
    id: ids.control,
    className: "provatia-field-control",
    name,
    autoComplete,
    inputMode,
    value,
    lang,
    dir,
    // The form that holds the field leaves the browser's own check out, so
    // a field left empty is refused in the words of its locale.
    required: isRequired,
    disabled: isDisabled,
    "aria-invalid": errorMessage === undefined ? undefined : true,
    "aria-describedby": describedBy(ids, description, errorMessage),
    onChange: (event: { readonly target: { readonly value: string } }) => {
      onChange?.(event.target.value);
    },
  };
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
      {lines === undefined ? (
        <input
          {...control}
          type={type}
          list={suggestions && `${ids.control}-suggestions`}
        />
      ) : (
        <textarea {...control} rows={lines} />
      )}
      {suggestions && (
        <datalist id={`${ids.control}-suggestions`}>
          {suggestions.map((suggestion) => (
            <option key={suggestion} value={suggestion} />
          ))}
        </datalist>
      )}
      <FieldNotes
        ids={ids}
        description={description}
        errorMessage={errorMessage}
      />
    </div>
  );
}
