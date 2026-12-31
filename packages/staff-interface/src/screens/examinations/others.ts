/**
 * The examinations that a candidate of another may still take, as a make-up
 * examination, and what tells one from the other.
 */
import type { ListedExamination } from "@provatia/platform-client";

import { useEvery } from "../../api/lists.ts";
import type { Refusal } from "../../api/refusal.tsx";
import type { ExaminationsStrings } from "../../locales/part-strings.ts";
import { currentTime } from "../../time/current.ts";

/**
 * Those that are still open or to come, without the examination `id`, which
 * offers `test`: of the same test first, and each by when it opens.
 */
export function useOthers(
  id: string,
  test: string | undefined,
): {
  readonly others: readonly ListedExamination[];
  readonly isRead: boolean;
  readonly refusal: Refusal | undefined;
} {
  const drafts = useEvery<ListedExamination>("/v1/examinations?state=draft");
  const published = useEvery<ListedExamination>(
    "/v1/examinations?state=published",
  );
  return {
    others: [...drafts.entries, ...published.entries]
      .filter(
        (each) => each.id !== id && Date.parse(each.closes_at) > currentTime(),
      )
      .toSorted(
        (one, other) =>
          Number(other.test === test) - Number(one.test === test) ||
          Date.parse(one.opens_at) - Date.parse(other.opens_at),
      ),
    isRead: drafts.isRead && published.isRead,
    refusal: drafts.refusal ?? published.refusal,
  };
}

/**
 * `examination` by `when` it opens, whether it is published, and its test,
 * since a make-up examination may have the title of the first.
 */
export function describedBy(
  when: string,
  { state, test_title: test }: ListedExamination,
  { examinations: words }: ExaminationsStrings,
): string {
  return [
    `${when}.`,
    ...(state === "draft" ? [words.isDraft] : []),
    ...(test === undefined ? [] : [words.testNamed(test)]),
  ].join(" ");
}
