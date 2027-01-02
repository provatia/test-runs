/**
 * The version of its test that a draft is given: another that there is, or the
 * next one, stored so that it holds the latest version of what it has in an
 * earlier one (`specs/platform/staff-interface/examinations` "Corrected
 * content before the publication").
 */
import type {
  AssembledTest,
  Examination,
  ExaminationInFull,
  ExchangedTest,
  QuestionsOfTest,
  SupersededContent,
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

/** A test, and the version of it that is to be its latest still, if any. */
type Offered = Pick<ExaminationInFull, "test"> &
  Partial<Pick<ExaminationInFull, "test_version">>;

/** What became of the version that was to hold the corrected content. */
export type Stored =
  | {
      /** Its number, unless it would hold none of it. */
      readonly version: number | undefined;
      /**
       * Whether the test was assembled, and so holds the latest version of
       * each question that its assembly names without one.
       */
      readonly isAssembled: boolean;
      /** What is not in it, since it gives other points than before. */
      readonly kept: readonly SupersededContent[];
      /**
       * The titles of the questions in it whose points could not be compared
       * with those before.
       */
      readonly uncompared: readonly string[];
    }
  /** The test has a later version than the draft offers. */
  | "changed"
  /** All that was corrected are questions that the test holds in sets alone. */
  | "in_sets";

/** The next version of a test that was imported or made from a template. */
async function exchange(
  operation: Operation,
  draft: Offered,
  corrected: readonly SupersededContent[],
): Promise<Stored | undefined> {
  const { test, test_version: offered } = draft;
  const held = await operation.send<QuestionsOfTest>(
    "GET",
    `/v1/tests/${test}/questions`,
  );
  if (held === undefined) {
    return undefined;
  }
  const { version, parts } = held.value;
  if (offered !== undefined && version !== offered) {
    return "changed";
  }
  const questions = parts
    .flatMap(({ sections }) => sections)
    .flatMap((section) => section.questions)
    .flatMap(({ place, item, version: before, exchangeable }) => {
      const later = corrected.find(({ id }) => id === item);
      return exchangeable && later && later.latest_version > before
        ? [{ place, item, version: later.latest_version }]
        : [];
    });
  if (
    questions.length === 0 &&
    corrected.every(({ kind }) => kind === "item")
  ) {
    return "in_sets";
  }
  const sets = corrected
    .filter(({ kind }) => kind === "section")
    .map(({ id, latest_version: latest }) => ({
      question_set: id,
      version: latest,
    }));
  const stored = await operation.answerTo<ExchangedTest>(
    "POST",
    `/v1/tests/${test}/question-exchanges`,
    { body: { version, questions, question_sets: sets } },
  );
  if (stored === undefined) {
    return undefined;
  }
  if (stored.ok) {
    const { version: next, unchecked_places: unchecked } = stored.value;
    const uncompared = parts
      .flatMap(({ sections }) => sections)
      .flatMap((section) => section.questions)
      .flatMap(({ place, title }) =>
        unchecked.includes(place) ? [title] : [],
      );
    return { version: next, isAssembled: false, kept: [], uncompared };
  }
  const refused = (pointer: string) =>
    stored.problem?.errors?.some(
      (entry) => "field" in entry && entry.field === pointer,
    );
  const kept = corrected.filter(
    ({ id }) =>
      questions.some(
        ({ item }, at) =>
          item === id && refused(`/questions/${String(at)}/item`),
      ) ||
      sets.some(
        (set, at) =>
          set.question_set === id &&
          refused(`/question_sets/${String(at)}/version`),
      ),
  );
  if (kept.length === 0) {
    return undefined;
  }
  // The page names what was refused, and the rest is stored without it.
  operation.refuse();
  const rest = corrected.filter((content) => !kept.includes(content));
  const without =
    rest.length === 0 ? "in_sets" : await exchange(operation, draft, rest);
  return without === "in_sets"
    ? { version: undefined, isAssembled: false, kept, uncompared: [] }
    : typeof without === "object"
      ? { ...without, kept: [...kept, ...without.kept] }
      : without;
}

/**
 * Stores the next version of the test of `draft`, with `corrected`, what it
 * holds in an earlier version than there is, in the latest, and `left`, the
 * rest of that, in the version it has, and resolves with what became of it, or
 * with `undefined` once a request was refused. A passage is in its latest in
 * any next version.
 */
export async function storeCorrected(
  operation: Operation,
  draft: Offered,
  corrected: readonly SupersededContent[],
  left: readonly SupersededContent[] = [],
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
  if (offered !== undefined && version !== offered) {
    return "changed";
  }
  // A passage comes in its latest version with the questions about it.
  let isTaken = corrected.some(({ kind }) => kind === "stimulus");
  const raised = <Named extends { readonly version?: number }>(
    named: Named,
    of: string,
  ): Named => {
    const later = corrected.find(({ id }) => id === of);
    isTaken ||= later !== undefined;
    const version =
      later === undefined
        ? (named.version ?? left.find(({ id }) => id === of)?.version)
        : named.version && later.latest_version;
    return version === undefined ? named : { ...named, version };
  };
  const parts = assembly.parts.map((part) => ({
    ...part,
    sections: part.sections.map((section) =>
      "items" in section
        ? {
            ...section,
            items: section.items.map((item) => raised(item, item.item)),
          }
        : raised(section, section.question_set),
    ),
  }));
  if (!isTaken) {
    return "in_sets";
  }
  const stored = await operation.send<Test>(
    "POST",
    `/v1/tests/${test}/versions`,
    { body: { ...assembly, parts } },
  );
  return (
    stored && {
      version: stored.value.version,
      isAssembled: true,
      kept: [],
      uncompared: [],
    }
  );
}
