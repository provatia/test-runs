/**
 * What the papers of a test are worth while its author edits it, where one
 * candidate can reach more points than another
 * (`specs/platform/staff-interface/tests` "Papers of unequal worth in the
 * assembly"). The platform says it of the version stored.
 */
import type { PaperPoints } from "@provatia/platform-client";

import { enteredNumber } from "../../../language/entered-number.ts";
import type { Contents } from "../listed.ts";
import type { DraftItem, DraftSection } from "./draft.ts";

function sumOf(points: readonly number[]): number {
  return points.reduce((sum, each) => sum + each, 0);
}

/**
 * The points of the content object `id` in the version that the draft takes,
 * `undefined` for the latest, where the item bank says them: it does of the
 * latest alone.
 */
function pointsIn(
  contents: Contents,
  id: string,
  version: number | undefined,
): number | undefined {
  const content = contents.get(id);
  return version === undefined || version === content?.version
    ? content?.points
    : undefined;
}

/** The points of an item in the version that the draft takes, where known. */
export function pointsOf(
  { item, version }: DraftItem,
  contents: Contents,
): number | undefined {
  return pointsIn(contents, item, version);
}

/**
 * What the papers of `sections` are worth: of each as many questions as it
 * gives, those worth least and those worth most. A section without a title is
 * named by its number. `undefined` where every paper is worth the same, and
 * while the points of a question are not known, as those of a question set
 * that gives some of its own are not.
 */
export function paperPointsOf(
  sections: readonly DraftSection[],
  contents: Contents,
): PaperPoints | undefined {
  const unequal: PaperPoints["sections"][number][] = [];
  let least = 0;
  let most = 0;
  for (const [index, section] of sections.entries()) {
    const { items, questionSet, select } = section;
    const points =
      questionSet === undefined
        ? items.map((item) => pointsOf(item, contents))
        : [pointsIn(contents, questionSet.id, questionSet.version)];
    if (!points.every((each) => each !== undefined)) {
      return undefined;
    }
    const sorted = points.toSorted((one, other) => one - other);
    const count = sorted.length;
    const entered = enteredNumber(select);
    const given =
      typeof entered === "number" ? Math.min(entered, count) : count;
    const fewest = sumOf(sorted.slice(0, given));
    const greatest = sumOf(sorted.slice(count - given));
    if (fewest < greatest) {
      unequal.push({
        title: section.title.trim() || String(index + 1),
        select: given,
        items: count,
      });
    }
    least += fewest;
    most += greatest;
  }
  return unequal.length === 0 ? undefined : { least, most, sections: unequal };
}
