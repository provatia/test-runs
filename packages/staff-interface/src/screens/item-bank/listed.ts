/** Content objects of the item bank read together, by their identifiers. */
import type {
  Answer,
  Assembly,
  ListedContent,
} from "@provatia/platform-client";

import { request } from "../../api/api.ts";
import { type Loaded, useReading } from "../../api/loading.ts";

/**
 * Content objects of the item bank by their identifiers, `undefined` for one
 * that is gone.
 */
export type Contents = ReadonlyMap<string, ListedContent | undefined>;

/** How many content objects the platform lists by their identifiers at once. */
const LISTED_TOGETHER = 100;

/** The identifiers of the items and the question sets that `assembly` names. */
export function contentsOf(assembly: Assembly): readonly string[] {
  return assembly.parts.flatMap(({ sections }) =>
    sections.flatMap((section) =>
      "question_set" in section
        ? [section.question_set]
        : section.items.map(({ item }) => item),
    ),
  );
}

/**
 * Reads the content objects whose identifiers `ids` holds, separated by
 * commas, until `signal` is aborted.
 */
export async function readListed(
  ids: string,
  signal: AbortSignal,
): Promise<Answer<Contents>> {
  const each = [...new Set(ids.split(",").filter(Boolean))];
  const runs = Array.from(
    { length: Math.ceil(each.length / LISTED_TOGETHER) },
    (_, run) => each.slice(run * LISTED_TOGETHER, (run + 1) * LISTED_TOGETHER),
  );
  const answers = await Promise.all(
    runs.map((run) =>
      request<{ readonly data: readonly ListedContent[] }>(
        "GET",
        `/v1/content?ids=${run.join(",")}`,
        { signal },
      ),
    ),
  );
  const found = new Map<string, ListedContent | undefined>(
    each.map((id) => [id, undefined]),
  );
  for (const answer of answers) {
    if (!answer.ok) {
      return answer;
    }
    for (const content of answer.value.data) {
      found.set(content.id, content);
    }
  }
  return { ok: true, value: found };
}

/** The content objects `ids`, none of which is asked for while it is absent. */
export function useListed(
  ids: readonly string[] | undefined,
): Loaded<Contents> {
  return useReading(ids?.join(","), readListed);
}
