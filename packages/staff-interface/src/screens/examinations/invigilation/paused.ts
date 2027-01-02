/** What is said of a candidate whom staff paused. */
import type { ObservedEntry } from "@provatia/platform-client";
import { useCallback } from "react";

import { actorName, useActorNames } from "../../../api/actor-names.tsx";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { shownClock } from "../../../time/shown.ts";
import { unheardSince } from "./observation.ts";

/**
 * Says of an entry that is paused when and by whom, whether alone, with its
 * room, or with everyone, and since when it has no connection, if it has none.
 */
export function usePausedWords(): (entry: ObservedEntry) => string {
  const words = examinationsStrings.useStrings().invigilation;
  const { actors } = useStrings();
  const names = useActorNames();
  const language = useLanguage();
  return useCallback(
    (entry) => {
      const by = entry.attempt?.suspended_by;
      const unheard = unheardSince(entry);
      return [
        by === undefined
          ? words.isPaused
          : words.pausedAt[by.extent](
              shownClock(by.asked_at, language),
              actorName(by.actor, names, actors) ?? by.actor,
            ),
        ...(unheard === undefined
          ? []
          : [words.isCutOff(shownClock(unheard, language))]),
      ].join(", ");
    },
    [words, actors, names, language],
  );
}
