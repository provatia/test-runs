/**
 * What an author has chosen for the sections of a test template, and what is
 * still missing of it: the points a section asks for, a question for each of
 * its places, or questions that score as it does
 * (`specs/platform/test-templates` "Points of a section", "Places of a
 * section", "Points of an answer").
 */
import type {
  ListedContent,
  QuestionKind,
  TemplateSection,
  TestTemplate,
} from "@provatia/platform-client";

import { type Answers, areAlike } from "../answer-points.ts";

/** A question, or a question set, chosen for a section. */
export interface Chosen {
  readonly id: string;
  readonly title: string;
  /** Its latest version when it was read last. */
  readonly version: number;
  /** How many questions it is: those of a set, or 1. */
  readonly questions: number;
  /** The points they give together at most. */
  readonly points: number;
  /** What one answer gives; absent until it is read from the item bank. */
  readonly answers?: Answers;
  /** The kinds of a question; absent for a question set. */
  readonly kinds?: readonly QuestionKind[] | undefined;
  /** Whether the item bank has it no more, so that it gives nothing. */
  readonly isGone?: boolean;
}

/** What an author has entered of the test of a template. */
export interface Filled {
  readonly title: string;
  /**
   * What is chosen for each section that has anything, by its QTI identifier,
   * in order. In a section with places, each question takes the next.
   */
  readonly sections: Readonly<Record<string, readonly Chosen[]>>;
}

/** The test of a template as an author finds it. */
export const EMPTY: Filled = { title: "", sections: {} };

/** The key under which the test of the template `id` is kept until created. */
export const draftKeyOf = (id: string): string => `template ${id}`;

/** What is chosen for a section that has nothing. */
const NOTHING: readonly Chosen[] = [];

/** `content`, which gives `points`, as it is chosen: `questions` questions. */
export function chosenOf(
  {
    id,
    title,
    version,
    question_kinds: kinds,
    answer_points: answers = [],
  }: ListedContent,
  points: number,
  questions = 1,
): Chosen {
  return { id, title, version, questions, points, answers, kinds };
}

/** Whether `chosen` is a question set. */
export function isSet({ id }: Chosen): boolean {
  return id.startsWith("sec_");
}

/** Whether `section` holds a page of instructions, which nobody chooses. */
export function isPage({ question_count: count }: TemplateSection): boolean {
  return count === 0;
}

/** The sections of `template` that questions are chosen for, in order. */
export function sectionsOf({
  parts,
}: TestTemplate): readonly TemplateSection[] {
  return parts
    .flatMap(({ sections }) => sections)
    .filter((section) => !isPage(section));
}

/** What `filled` has for `section`. */
export function chosenFor(
  { sections }: Filled,
  { qti_identifier: id }: TemplateSection,
): readonly Chosen[] {
  return sections[id] ?? NOTHING;
}

/** The identifiers of what `filled` has, each once. */
export function idsIn({ sections }: Filled): readonly string[] {
  return [
    ...new Set(
      Object.values(sections)
        .flat()
        .map(({ id }) => id),
    ),
  ];
}

/** `filled`, or {@link EMPTY} where nothing is entered. */
export function orEmpty(filled: Filled): Filled {
  return filled.title === "" &&
    Object.values(filled.sections).every((chosen) => chosen.length === 0)
    ? EMPTY
    : filled;
}

/** `filled` with what `change` makes of what is chosen for `section`. */
export function fill(
  filled: Filled,
  section: TemplateSection,
  change: (chosen: readonly Chosen[]) => readonly Chosen[],
): Filled {
  return orEmpty({
    ...filled,
    sections: {
      ...filled.sections,
      [section.qti_identifier]: change(chosenFor(filled, section)),
    },
  });
}

/**
 * `filled` with `added` put into `section` from the place `at`, after what it
 * has unless one is given, but for what a section holds already.
 */
export function choose(
  filled: Filled,
  section: TemplateSection,
  added: readonly Chosen[],
  at = Infinity,
): Filled {
  const taken = new Set(idsIn(filled));
  return fill(filled, section, (chosen) =>
    chosen.toSpliced(at, 0, ...added.filter(({ id }) => !taken.has(id))),
  );
}

/**
 * `filled` with each of `asked` as the item bank holds it, `held` having those
 * of them it still has.
 */
export function renewed(
  filled: Filled,
  asked: ReadonlySet<string>,
  held: ReadonlyMap<string, Chosen>,
): Filled {
  const renew = (chosen: Chosen): Chosen => {
    const now = held.get(chosen.id) ?? { ...chosen, isGone: true };
    return !asked.has(chosen.id) ||
      (now.version === chosen.version &&
        (now.isGone ?? false) === (chosen.isGone ?? false))
      ? chosen
      : now;
  };
  const before = Object.entries(filled.sections);
  const after = before.map(([id, chosen]) => [id, chosen.map(renew)] as const);
  const isSame = after.every(([, chosen], section) =>
    chosen.every((each, index) => each === before[section]?.[1][index]),
  );
  return isSame ? filled : { ...filled, sections: Object.fromEntries(after) };
}

/** The sum of `points`, which have at most 2 decimals each. */
function sum(points: readonly number[]): number {
  return Math.round(points.reduce((all, each) => all + each, 0) * 100) / 100;
}

/** How many questions `chosen` is, without those that are gone. */
export function questionsIn(chosen: readonly Chosen[]): number {
  return chosen.reduce(
    (count, { questions, isGone = false }) => count + (isGone ? 0 : questions),
    0,
  );
}

/** How many places `chosen` takes: one that is gone keeps its own. */
export function placesTaken(chosen: readonly Chosen[]): number {
  return chosen.reduce((count, { questions }) => count + questions, 0);
}

/** The points that `chosen` gives in `section`, each by the weight of its place. */
export function pointsIn(
  { places }: TemplateSection,
  chosen: readonly Chosen[],
): number {
  return sum(
    chosen
      .flatMap(({ points, questions, isGone = false }) =>
        Array.from({ length: questions }, () =>
          isGone ? 0 : points / questions,
        ),
      )
      .map((given, place) => given * (places?.[place]?.weight ?? 1)),
  );
}

/** Whether `chosen` scores as `section` asks, as far as that is known. */
export function isScoredAs(
  { answer_points: asked }: TemplateSection,
  { answers = [], isGone = false }: Chosen,
): boolean {
  return isGone || areAlike(answers, [asked]);
}

/** Whether what an answer to a question of `chosen` gives is not known. */
export function hasUnknown(chosen: readonly Chosen[]): boolean {
  return chosen.some(
    ({ answers, isGone = false }) => !isGone && answers?.length === 0,
  );
}

/** What a section lacks, or has too many or others of. */
export interface Lack {
  readonly of:
    "everything" | "points" | "tooManyPoints" | "questions" | "otherScoring";
  /** How many of them. */
  readonly count: number;
}

/** What `section` lacks with `chosen`, if anything. */
export function lackOf(
  section: TemplateSection,
  chosen: readonly Chosen[],
): Lack | undefined {
  if (isPage(section)) {
    return undefined;
  }
  if (chosen.length === 0) {
    return { of: "everything", count: section.points };
  }
  const others = chosen.filter((each) => !isScoredAs(section, each));
  if (others.length > 0) {
    return { of: "otherScoring", count: others.length };
  }
  const free = (section.places?.length ?? 0) - questionsIn(chosen);
  if (free > 0) {
    return { of: "questions", count: free };
  }
  const points = sum([section.points, -pointsIn(section, chosen)]);
  return points === 0
    ? undefined
    : {
        of: points > 0 ? "points" : "tooManyPoints",
        count: Math.abs(points),
      };
}
