/**
 * A checkbox group of the staff interface: the choices of which any number
 * is chosen, each with what it means.
 */
import type { ReactNode } from "react";

import { ChoiceGroup, type ChoiceGroupProps } from "./choice.tsx";

/** The properties of a checkbox group. */
export interface CheckboxGroupProps<
  Value extends string,
> extends ChoiceGroupProps<Value> {
  /** The values chosen. */
  readonly value: readonly Value[];
  /** What a choice does: it is given the values chosen, in the order shown. */
  readonly onChange?: (value: readonly Value[]) => void;
}

/** A checkbox group. */
export function CheckboxGroup<Value extends string>({
  value,
  onChange,
  ...group
}: CheckboxGroupProps<Value>): ReactNode {
  return (
    <ChoiceGroup
      {...group}
      type="checkbox"
      isSelected={(each) => value.includes(each)}
      onChange={(changed, isSelected) => {
        onChange?.(
          group.options
            .map((option) => option.value)
            .filter((each) =>
              each === changed ? isSelected : value.includes(each),
            ),
        );
      }}
    />
  );
}
