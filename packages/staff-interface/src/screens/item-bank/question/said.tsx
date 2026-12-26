/** The words of a question where they stand among those of the interface. */
import { directionOf } from "@provatia/player-components/direction";
import type { ReactNode } from "react";

import { questionStrings } from "../../../locales/part-strings.ts";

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
