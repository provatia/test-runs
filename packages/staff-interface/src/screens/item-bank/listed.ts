/** Content objects of the item bank read together, by their identifiers. */
import type { ListedContent } from "@provatia/platform-client";

import { request } from "../../api/api.ts";

/** How many content objects the platform lists by their identifiers at once. */
const LISTED_TOGETHER = 100;

/** The list `ids` in runs of as many as {@link listed} takes. */
export function runsOf(ids: readonly string[]): readonly (readonly string[])[] {
  return Array.from(
    { length: Math.ceil(ids.length / LISTED_TOGETHER) },
    (_, run) => ids.slice(run * LISTED_TOGETHER, (run + 1) * LISTED_TOGETHER),
  );
}

/** The content objects `ids`, a run of them, without those that are gone. */
export function listed(
  ids: readonly string[],
  signal: AbortSignal,
): ReturnType<typeof request<{ readonly data: readonly ListedContent[] }>> {
  return request("GET", `/v1/content?ids=${ids.join(",")}`, { signal });
}
