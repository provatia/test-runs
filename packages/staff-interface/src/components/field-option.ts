import type { ReactNode } from "react";

/** A choice of a select, a radio group, or a checkbox group. */
export interface FieldOption<Value extends string> {
  readonly value: Value;
  /** What the choice shows. */
  readonly label: string;
}

/** A choice of a field that shows every choice at once. */
export interface DescribedOption<
  Value extends string,
> extends FieldOption<Value> {
  /** What the choice means, shown under its label. */
  readonly description?: ReactNode;
}
