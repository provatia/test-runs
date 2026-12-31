/**
 * A choice of the staff interface: a native check box or radio button, its
 * label, and what it means; and a group of them under one label.
 */
import { type ReactNode, useId } from "react";

import { type DescribedOption, spokenIn } from "./field-option.ts";
import { describedBy, FieldNotes, useFieldIds } from "./field-parts.tsx";

interface ChoiceProps {
  readonly type: "checkbox" | "radio";
  /** The label, whose words are the choice's accessible name. */
  readonly label: ReactNode;
  /** Whether the label is announced and not shown. */
  readonly isLabelHidden?: boolean;
  readonly isSelected: boolean;
  /** Whether the choice is shown and announced as refused. */
  readonly isInvalid?: boolean;
  readonly isDisabled: boolean;
  /** The identifiers of the elements that describe it. */
  readonly describedBy: string | undefined;
  /** The name a radio button shares with the others of its group. */
  readonly name?: string;
  readonly value?: string;
  readonly onChange: (isSelected: boolean) => void;
}

/** A check box or a radio button with its label. */
export function Choice({
  type,
  label,
  isLabelHidden = false,
  isSelected,
  isInvalid = false,
  isDisabled,
  describedBy,
  name,
  value,
  onChange,
}: ChoiceProps): ReactNode {
  return (
    <label className="provatia-choice">
      <input
        type={type}
        className="provatia-check"
        checked={isSelected}
        disabled={isDisabled}
        name={name}
        value={value}
        aria-invalid={isInvalid ? true : undefined}
        aria-describedby={describedBy}
        onChange={(event) => onChange(event.target.checked)}
      />
      <span className={isLabelHidden ? "provatia-visually-hidden" : undefined}>
        {label}
      </span>
    </label>
  );
}

/** The properties of a field that shows every choice at once. */
export interface ChoiceGroupProps<Value extends string> {
  /** The label of the whole group, its accessible name. */
  readonly label: string;
  /** The language of the label, where that is not the interface's. */
  readonly language?: string;
  /**
   * Whether the label is announced and not shown, for a group whose place
   * says what it is of, such as an entry of a list.
   */
  readonly isLabelHidden?: boolean;
  /** Whether the choices stand beside each other, as many as fit. */
  readonly isRow?: boolean;
  /** The choices, in the order shown. */
  readonly options: readonly DescribedOption<Value>[];
  /** What the group is for, shown under its choices. */
  readonly description?: string;
  /**
   * Why the choice is refused; the group is shown invalid while it is
   * given.
   */
  readonly errorMessage?: string;
  /** Whether the group takes no choice until it is possible. */
  readonly isDisabled?: boolean;
}

/**
 * A group of choices of the type `type`, those for which `isSelected`
 * answers `true` selected; `onChange` is given each one changed.
 */
export function ChoiceGroup<Value extends string>({
  type,
  label,
  language,
  isLabelHidden = false,
  isRow = false,
  options,
  description,
  errorMessage,
  isDisabled = false,
  isSelected,
  onChange,
}: ChoiceGroupProps<Value> & {
  readonly type: "checkbox" | "radio";
  readonly isSelected: (value: Value) => boolean;
  readonly onChange: (value: Value, isSelected: boolean) => void;
}): ReactNode {
  const ids = useFieldIds();
  const name = useId();
  const notes = describedBy(ids, description, errorMessage);
  const isInvalid = errorMessage !== undefined;
  return (
    <div
      className="provatia-field"
      role={type === "radio" ? "radiogroup" : "group"}
      aria-labelledby={ids.control}
      aria-describedby={notes}
      aria-invalid={type === "radio" && isInvalid ? true : undefined}
    >
      <span
        id={ids.control}
        className={
          isLabelHidden ? "provatia-visually-hidden" : "provatia-field-label"
        }
        {...spokenIn(language)}
      >
        {label}
      </span>
      <div className={isRow ? "provatia-choice-row" : undefined}>
        {options.map((option, index) => {
          // A value, such as the name of a room, may hold a space, at which
          // `aria-describedby` would divide it.
          const meaning = `${ids.control}-${String(index)}`;
          return (
            <div key={option.value}>
              <Choice
                type={type}
                label={
                  <span {...spokenIn(option.language)}>{option.label}</span>
                }
                isSelected={isSelected(option.value)}
                isInvalid={type === "checkbox" && isInvalid}
                isDisabled={isDisabled}
                describedBy={
                  [option.description && meaning, notes]
                    .filter(Boolean)
                    .join(" ") || undefined
                }
                name={name}
                value={option.value}
                onChange={(selected) => onChange(option.value, selected)}
              />
              {option.description === undefined ? null : (
                <span id={meaning} className="provatia-field-description">
                  {option.description}
                </span>
              )}
            </div>
          );
        })}
      </div>
      <FieldNotes
        ids={ids}
        description={description}
        errorMessage={errorMessage}
      />
    </div>
  );
}
