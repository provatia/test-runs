/** The choices of the fields that offer some. */
import { directionOf } from "@provatia/player-components/direction";
import type { ReactNode } from "react";

/** A choice of a select, a radio group, or a checkbox group. */
export interface FieldOption<Value extends string> {
  readonly value: Value;
  /** What the choice shows. */
  readonly label: string;
  /** The language of the label, where that is not the interface's. */
  readonly language?: string;
}

/** A choice of a field that shows every choice at once. */
export interface DescribedOption<
  Value extends string,
> extends FieldOption<Value> {
  /** What the choice means, shown under its label. */
  readonly description?: ReactNode;
}

/** The attributes of what holds words in `language`, if one is given. */
export function spokenIn(language: string | undefined): {
  readonly lang?: string;
  readonly dir?: "ltr" | "rtl";
} {
  return language === undefined
    ? {}
    : { lang: language, dir: directionOf(language) };
}
