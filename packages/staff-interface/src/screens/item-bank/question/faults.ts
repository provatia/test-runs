/** What a press found missing in a question, for the fields that lack it. */
import type { QuestionStrings } from "../../../locales/part-strings.ts";
import type { Fault } from "./answers/asked.ts";

/** What the fields of a question are told of what is missing. */
export interface Faults {
  /** Whether what is missing was looked for. */
  readonly isChecked: boolean;
  /** The property that shows what to do in the field at `place`. */
  readonly at: (place: string) => { readonly errorMessage?: string };
}

/**
 * What `faults` tell the fields in `words`; `undefined` while nothing was
 * looked for. A description that is missing, and a formula that cannot be read,
 * are said by the text that has the picture or the formula.
 */
export function faultsIn(
  faults: readonly Fault[] | undefined,
  { rules }: QuestionStrings,
): Faults {
  const byPlace = new Map(
    faults?.flatMap(({ kind, at }) =>
      kind === "description" || kind === "formula"
        ? []
        : [[at, rules[kind]] as const],
    ),
  );
  return {
    isChecked: faults !== undefined,
    at: (place) => {
      const errorMessage = byPlace.get(place);
      return errorMessage === undefined ? {} : { errorMessage };
    },
  };
}
