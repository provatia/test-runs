/**
 * A radio group of the staff interface: the choices of which one is chosen,
 * each with what it means. It shows every choice at once, where a select
 * shows the one chosen.
 */
import type { ReactNode } from "react";

import { ChoiceGroup, type ChoiceGroupProps } from "./choice.tsx";

/** The properties of a radio group. */
export interface RadioGroupProps<
  Value extends string,
> extends ChoiceGroupProps<Value> {
  /** The value chosen, or `undefined` while none is. */
  readonly value: Value | undefined;
  /** What a choice does. */
  readonly onChange?: (value: Value) => void;
}

/** A radio group. */
export function RadioGroup<Value extends string>({
  value,
  onChange,
  ...group
}: RadioGroupProps<Value>): ReactNode {
  return (
    <ChoiceGroup
      {...group}
      type="radio"
      isSelected={(each) => each === value}
      onChange={(chosen) => {
        onChange?.(chosen);
      }}
    />
  );
}
