/** The topics that questions of the item bank have. */
import type { Topic } from "@provatia/platform-client";

import { useEvery } from "../api/loading.ts";

/** The topics in use, none until they are read. */
export function useTopics(): readonly string[] {
  return useEvery<Topic>("/v1/topics", { isAside: true }).entries.map(
    ({ topic }) => topic,
  );
}
