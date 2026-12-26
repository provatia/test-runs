/** The topics that questions of the item bank have. */
import type { Topic } from "@provatia/platform-client";
import { useMemo } from "react";

import { useEvery } from "../api/lists.ts";
import { byName } from "../language/by-name.ts";
import { useLanguage } from "../locales/localization.tsx";

/** The topics in use, by their names, none until they are read. */
export function useTopics(): readonly string[] {
  const language = useLanguage();
  const { entries } = useEvery<Topic>("/v1/topics", { isAside: true });
  return useMemo(
    () =>
      byName(
        entries.map(({ topic }) => topic),
        (topic) => topic,
        language,
      ),
    [entries, language],
  );
}
