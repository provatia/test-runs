/** The words of a question where they stand among those of the interface. */
import { directionOf } from "@provatia/player-components/direction";
import type { ReactNode } from "react";

import type { FieldOption } from "../../../components/index.ts";
import { questionStrings } from "../../../locales/part-strings.ts";
import { nameOf } from "./words.ts";

/**
 * Gives a choice of a field what the markup `text` of a question in `language`
 * says, or that a picture stands there.
 */
export function useNamed(
  language: string,
): (text: string) => Pick<FieldOption<string>, "label" | "language"> {
  const { picture } = questionStrings.useStrings();
  return (text) => {
    const label = nameOf(text);
    return label === "" ? { label: picture } : { label, language };
  };
}

/** The `words` of a question in `language`, or that a picture stands there. */
export function Said({
  words,
  language,
}: {
  readonly words: string;
  readonly language: string;
}): ReactNode {
  const { picture } = questionStrings.useStrings();
  return words === "" ? (
    picture
  ) : (
    <span lang={language} dir={directionOf(language)}>
      {words}
    </span>
  );
}
