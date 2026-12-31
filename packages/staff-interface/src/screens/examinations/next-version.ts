/**
 * The version of its test that a draft is given: another that there is, or the
 * next one, stored so that it holds the questions corrected in another
 * examination (`specs/platform/staff-interface/examinations` "Corrected
 * questions before the publication").
 */
import type {
  AssembledTest,
  Examination,
  ExaminationInFull,
  ExchangedTest,
  QuestionsOfTest,
  Test,
} from "@provatia/platform-client";

import type { CarriedOut, Operation, Read } from "../../api/operation.ts";

/** Has the draft `id`, read as `read`, offer `version` of its test. */
export function giveVersion(
  operation: Operation,
  { id }: ExaminationInFull,
  read: Read,
  version: number,
): Promise<CarriedOut<Examination> | undefined> {
  return operation.send<Examination>("PATCH", `/v1/examinations/${id}`, {
    body: { test_version: version },
    mediaType: "application/merge-patch+json",
    changes: read,
  });
}

/** Later versions of questions, by their identifiers. */
export type Corrected = ReadonlyMap<string, number>;

/** What became of the version that was to hold the corrected questions. */
export type Stored =
  /**
   * It is stored, under this number; where the test was assembled, with the
   * latest version of each question that its assembly names without one.
   */
  | { readonly version: number; readonly isAssembled: boolean }
  /** The test has a later version than the draft offers. */
  | "changed"
  /** The test holds none of them itself, but in question sets. */
  | "in_sets";

/** The next version of a test that was imported or made from a template. */
async function exchange(
  operation: Operation,
  { test, test_version: offered }: ExaminationInFull,
  corrected: Corrected,
): Promise<Stored | undefined> {
  const held = await operation.send<QuestionsOfTest>(
    "GET",
    `/v1/tests/${test}/questions`,
  );
  if (held === undefined) {
    return undefined;
  }
  const { version, parts } = held.value;
  if (version !== offered) {
    return "changed";
  }
  const questions = parts
    .flatMap(({ sections }) => sections)
    .flatMap((section) => section.questions)
    .flatMap(({ place, item, version: before, exchangeable }) => {
      const later = corrected.get(item) ?? before;
      return exchangeable && later > before
        ? [{ place, item, version: later }]
        : [];
    });
  if (questions.length === 0) {
    return "in_sets";
  }
  const stored = await operation.send<ExchangedTest>(
    "POST",
    `/v1/tests/${test}/question-exchanges`,
    { body: { version, questions } },
  );
  return stored && { version: stored.value.version, isAssembled: false };
}

/**
 * Stores the next version of the test of `draft`, with the versions `corrected`
 * of its questions, or later ones, in place of the earlier ones, and resolves
 * with what became of it, or with `undefined` once a request was refused.
 */
export async function storeCorrected(
  operation: Operation,
  draft: ExaminationInFull,
  corrected: Corrected,
): Promise<Stored | undefined> {
  const { test, test_version: offered } = draft;
  const held = await operation.answerTo<AssembledTest>(
    "GET",
    `/v1/tests/${test}/assembly`,
  );
  if (held?.ok !== true) {
    return held?.problem?.code === "test_not_assembled"
      ? exchange(operation, draft, corrected)
      : undefined;
  }
  const { assembly, version } = held.value;
  if (version !== offered) {
    return "changed";
  }
  let count = 0;
  const parts = assembly.parts.map((part) => ({
    ...part,
    sections: part.sections.map((section) =>
      "items" in section
        ? {
            ...section,
            items: section.items.map((item) => {
              const later = corrected.get(item.item) ?? 0;
              const { version: chosen = 0 } = item;
              if (later <= chosen) {
                return item;
              }
              count += 1;
              return chosen === 0 ? item : { ...item, version: later };
            }),
          }
        : section,
    ),
  }));
  if (count === 0) {
    return "in_sets";
  }
  const stored = await operation.send<Test>(
    "POST",
    `/v1/tests/${test}/versions`,
    { body: { ...assembly, parts } },
  );
  return stored && { version: stored.value.version, isAssembled: true };
}
