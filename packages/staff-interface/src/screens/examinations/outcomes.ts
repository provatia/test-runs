/**
 * What the outcomes of a test are called where a staff member chooses among
 * them, and which are one score: those that candidates do not read have no
 * label, and a test assembled here declares one for the whole of it, for
 * each test part, and for each section, however few it has.
 */
import type { DeclaredOutcome } from "@provatia/platform-client";

import type { Strings } from "../../locales/locale.ts";

/** The outcome that is the score of a whole test. */
const TOTAL = "SCORE";

/** The outcome that says whether a candidate passed a test. */
export const PASS = "PASS";

/** A test part, or a section of one. */
interface Held {
  readonly identifier: string;
  readonly title: string;
}

/** What the outcomes of a test are called by. */
interface ScoredTest {
  readonly outcomes: readonly DeclaredOutcome[];
  readonly parts: readonly (Held & { readonly sections: readonly Held[] })[];
}

/** An outcome of a test, by what a person calls it. */
export interface NamedOutcome extends DeclaredOutcome {
  readonly name: string;
  /** Whether it ranks candidates as another one does. */
  readonly isRepeated: boolean;
}

/** Whether `test`, assembled here, has a pass mark. */
export function hasPassMark({
  outcomes,
}: Pick<ScoredTest, "outcomes">): boolean {
  return outcomes.some(({ identifier }) => identifier === PASS);
}

/**
 * The outcomes of a test that are the score of another over again: that of
 * the only test part, which is the whole test, and that of the only section
 * of a test part. One that candidates read, by its label, is kept.
 */
function repeatedIn({ outcomes, parts }: ScoredTest): ReadonlySet<string> {
  const labels = new Map(
    outcomes.map(({ identifier, label }) => [identifier, label]),
  );
  return new Set(
    parts.flatMap(({ identifier, sections }) => {
      const same = [
        ...(parts.length === 1 ? [TOTAL] : []),
        identifier,
        ...(sections.length === 1
          ? sections.map((only) => only.identifier)
          : []),
      ].filter((one) => labels.has(one));
      const kept = same.filter(
        (one) => one === TOTAL || labels.get(one) !== undefined,
      );
      return same.filter(
        (one) => !(kept.length === 0 ? same.slice(0, 1) : kept).includes(one),
      );
    }),
  );
}

/**
 * What the outcome `identifier` of a whole test is called, the total score or
 * whether a candidate passed, if it is one of these.
 */
export function ofWholeTest(
  identifier: string,
  words: Strings["scores"],
): string | undefined {
  return identifier === TOTAL
    ? words.total
    : identifier === PASS
      ? words.passed
      : undefined;
}

/**
 * The outcomes of `test`, each called by the label its candidates read, or by
 * the title of the test part or section it is the score of. Where another has
 * the same name, the sections it is the score of tell it apart, numbered as
 * the editor of a test numbers them, and its identifier where it is of none.
 */
export function namedOutcomes(
  test: ScoredTest,
  words: Strings["scores"],
): readonly NamedOutcome[] {
  const places = new Map<
    string,
    { readonly title: string; readonly first: number; readonly last: number }
  >();
  let before = 0;
  for (const { sections, ...part } of test.parts) {
    const last = before + sections.length;
    places.set(part.identifier, { ...part, first: before + 1, last });
    sections.forEach((section, index) => {
      const number = before + index + 1;
      places.set(section.identifier, {
        ...section,
        first: number,
        last: number,
      });
    });
    before = last;
  }
  const repeated = repeatedIn(test);
  const called = test.outcomes.map((outcome) => {
    const { identifier, label, base_type: type } = outcome;
    const place = places.get(identifier);
    const ofWhole =
      identifier === PASS && type !== "boolean"
        ? undefined
        : ofWholeTest(identifier, words);
    return {
      ...outcome,
      name: label ?? place?.title ?? ofWhole ?? identifier,
      place,
      isRepeated: repeated.has(identifier),
    };
  });
  return called.map(({ place, ...outcome }) => {
    const { identifier, name, isRepeated } = outcome;
    const alike = called.filter(
      (each) => each.name === name && !each.isRepeated,
    );
    return isRepeated || alike.length === 1
      ? outcome
      : {
          ...outcome,
          name:
            place !== undefined
              ? words.ofSections(name, place.first, place.last)
              : alike.filter((each) => each.place === undefined).length > 1
                ? `${name} (${identifier})`
                : name,
        };
  });
}
