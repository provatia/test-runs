/** Kinds of question, as a list in a sentence. */
import type { QuestionKind } from "@provatia/platform-client";
import { useCallback } from "react";

import { useLanguage, useStrings } from "../locales/localization.tsx";

/**
 * Names kinds of question one after another, the first alone with a capital,
 * so that a name of several words is read as one of the list.
 */
export function useKindNames(): (kinds: readonly QuestionKind[]) => string {
  const { questionKinds: names } = useStrings().content;
  const language = useLanguage();
  return useCallback(
    (kinds) =>
      kinds
        .map((kind, index) =>
          index === 0 ? names[kind] : names[kind].toLocaleLowerCase(language),
        )
        .join(", "),
    [names, language],
  );
}
