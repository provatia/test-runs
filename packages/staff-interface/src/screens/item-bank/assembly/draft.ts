/**
 * The assembly of a test as an author edits it, the changes of it, the
 * request it is sent as, and the place in that request of each section and
 * item, by which the API names what it refuses.
 */
import type { Assembly, QuestionSet } from "@provatia/platform-client";

import {
  enteredNumber,
  enteredPoints,
  enteredSeconds,
  writtenSeconds,
} from "../../../language/entered-number.ts";
import { isBlank } from "../question/words.ts";

/** An item of a section. */
export interface DraftItem {
  /** Tells the item from its like, since a test may take one twice. */
  readonly key: string;
  /** Its identifier in the item bank. */
  readonly item: string;
  /** The version taken, or `undefined` for the latest when it is sent. */
  readonly version: number | undefined;
}

/** A question set in a test part, as the API states it. */
type SetInTest = Extract<
  Assembly["parts"][number]["sections"][number],
  { readonly question_set: string }
>;

/** A section that a test states itself. */
type WrittenSection = Exclude<
  Assembly["parts"][number]["sections"][number],
  SetInTest
>;

/**
 * What a candidate may do at the items of a section. What it leaves out is
 * that of {@link USUAL_RULES}.
 */
export type Rules = NonNullable<WrittenSection["rules"]>;

/** The rules where a test states no other. */
export const USUAL_RULES: Required<Rules> = {
  tries: 1,
  may_skip: true,
  may_be_incomplete: true,
  may_comment: false,
  may_read_again: true,
  may_read_explanations: true,
  may_read_solutions: true,
};

/**
 * The rules that hold nobody where the answers of a test are sent together,
 * which the API therefore refuses there.
 */
const OF_SINGLE_ANSWERS: ReadonlySet<string> = new Set<keyof Rules>([
  "tries",
  "may_skip",
  "may_be_incomplete",
]);

/** The question set that stands in a test in the place of a section. */
export interface PlacedSet {
  /** Its identifier in the item bank. */
  readonly id: string;
  /** The version taken, or `undefined` for the latest when it is sent. */
  readonly version: number | undefined;
}

/** A section. */
export interface DraftSection {
  readonly key: string;
  /**
   * The question set that stands here in place of a section, whose title,
   * instructions, and items are its own. The test states of it a least score
   * and an identifier alone, and the other members below but the title and the
   * rules are empty.
   */
  readonly questionSet?: PlacedSet;
  /** Empty, where the test has no other, for the title of the test. */
  readonly title: string;
  /** The QTI identifier, empty for one the assessment platform generates. */
  readonly qtiIdentifier: string;
  /**
   * Whether candidates cannot go back from it to the section before, so that
   * a test part begins with it, as one does with the first.
   */
  readonly closesBefore: boolean;
  /** What the test states of the test part that begins with it. */
  readonly part?: {
    readonly qtiIdentifier: string;
    /** Its title, where it is another than that of the section. */
    readonly title: string | undefined;
    readonly rules: Rules;
  };
  /** The time limit, as `enteredSeconds` reads it; empty for none. */
  readonly timeLimit: string;
  /** The markup of what candidates read with each item, empty for none. */
  readonly instructions: string;
  /** Its rules, those its test part states for it included. */
  readonly rules: Rules;
  /** The least score to pass with, as entered; empty for none. */
  readonly passScore: string;
  readonly items: readonly DraftItem[];
  readonly isShuffled: boolean;
  /** How many of its items are presented, as entered; empty for every one. */
  readonly select: string;
}

/** What the score of a test is. */
export type ScoreScale = Assembly["score_scale"];

/** The scores of a test that candidates read. */
type ShownScores = NonNullable<Assembly["scores_shown"]>;

/** What candidates read: the total alone, or a score of each of these too. */
export type ScoresShown = "total" | NonNullable<ShownScores["each"]>;

/** The assembly. */
export interface Draft {
  /**
   * What it changes, in the version the author read: a colleague may have
   * saved another by the time the author returns to it. A new one changes
   * none.
   */
  readonly changes?: { readonly content: string; readonly version: number };
  readonly title: string;
  readonly navigation: Assembly["navigation_mode"];
  readonly explanations: Assembly["explanations_shown"];
  /** The time limit, as `enteredSeconds` reads it; empty for none. */
  readonly timeLimit: string;
  /** The time before which nobody ends it, likewise. */
  readonly leastTime: string;
  /** The markup of what candidates read with each item, empty for none. */
  readonly instructions: string;
  /** What its score is. */
  readonly scale: ScoreScale;
  /** The least score to pass with, as entered; empty for none. */
  readonly passScore: string;
  /** The label by which candidates read whether they passed. */
  readonly passLabel: string;
  readonly scoresShown: ScoresShown;
  /** The label by which candidates read the total. */
  readonly totalLabel: string;
  /**
   * The label by which candidates who read the score of each topic read that
   * of the items without one.
   */
  readonly withoutTopicLabel: string;
  readonly sections: readonly DraftSection[];
}

/** The labels a new test is given until its author enters others. */
export interface ProposedLabels {
  readonly total: string;
  readonly passed: string;
  readonly withoutTopic: string;
}

/**
 * A test without a title, which holds `sections`, gone through freely, with
 * its explanations after it and its score out of 100.
 */
export function newDraft(
  { total, passed, withoutTopic }: ProposedLabels,
  sections: readonly DraftSection[],
): Draft {
  return {
    title: "",
    navigation: "nonlinear",
    explanations: "after_test",
    timeLimit: "",
    leastTime: "",
    instructions: "",
    scale: "out_of_100",
    passScore: "",
    passLabel: passed,
    scoresShown: "total",
    totalLabel: total,
    withoutTopicLabel: withoutTopic,
    sections,
  };
}

/**
 * The test parts of `sections`, each the sections that candidates move
 * through together.
 */
export function partsOf(
  sections: readonly DraftSection[],
): readonly (readonly DraftSection[])[] {
  const parts: DraftSection[][] = [];
  for (const section of sections) {
    const last = parts.at(-1);
    if (last === undefined || section.closesBefore) {
      parts.push([section]);
    } else {
      last.push(section);
    }
  }
  return parts;
}

/** Whether `draft`, or a section of it, has a least score to pass with. */
export function hasPassScore(draft: Draft): boolean {
  return [draft, ...draft.sections].some(
    ({ passScore }) => passScore.trim() !== "",
  );
}

/**
 * Whether candidates hand in each answer of a test by itself, and not those
 * of a test part together at its end.
 */
export function takesSingleAnswers({
  explanations,
}: Pick<Draft, "explanations">): boolean {
  return explanations === "after_each_item";
}

/** Whether `rules` ask for a complete answer to every question. */
export function needsAnswers(rules: Rules): boolean {
  return rules.may_skip === false && rules.may_be_incomplete === false;
}

/**
 * Whether `rules` hold candidates to something in the test `draft` that its
 * form does not ask, since the API stated it.
 */
export function hasOtherRules(
  rules: Rules,
  draft: Pick<Draft, "explanations">,
): boolean {
  const {
    may_skip: maySkip,
    may_be_incomplete: mayBeIncomplete,
    ...others
  } = {
    ...USUAL_RULES,
    ...rules,
  };
  return (
    !others.may_read_again ||
    !others.may_read_explanations ||
    !others.may_read_solutions ||
    (takesSingleAnswers(draft) && maySkip !== mayBeIncomplete)
  );
}

/** What a section of the test is called, and whether it is a question set. */
export interface SectionName {
  readonly name: string;
  /** Whether it is a question set, whose items are changed in it alone. */
  readonly isQuestionSet: boolean;
}

/** A place among the items of the sections, each from 0. */
export interface Place {
  readonly section: number;
  readonly item: number;
}

/** A change of a draft. */
export type Change =
  | {
      readonly kind: "settings";
      readonly settings: Partial<Omit<Draft, "sections">>;
    }
  /** Adds an empty section, with the rules of the last. */
  | { readonly kind: "add section" }
  /**
   * Puts the latest version of the question set `set` at the end, or in the
   * place of a section in which nothing was entered.
   */
  | {
      readonly kind: "add question set";
      readonly set: string;
      readonly title: string;
    }
  | { readonly kind: "remove section"; readonly section: string }
  /** Puts back a section that was removed from the place `at`. */
  | {
      readonly kind: "return section";
      readonly section: DraftSection;
      readonly at: number;
    }
  | {
      readonly kind: "move section";
      readonly from: number;
      readonly to: number;
    }
  | {
      readonly kind: "section";
      readonly section: string;
      readonly settings: Partial<Omit<DraftSection, "key" | "items">>;
    }
  | {
      readonly kind: "add items";
      readonly section: string;
      readonly items: readonly string[];
    }
  | { readonly kind: "remove item"; readonly item: string }
  /** Puts back an item that was removed from the place `at` of `section`. */
  | {
      readonly kind: "return item";
      readonly section: string;
      readonly item: DraftItem;
      readonly at: number;
    }
  | {
      readonly kind: "move item";
      readonly item: string;
      readonly to: Place;
    }
  | {
      readonly kind: "item";
      readonly item: string;
      readonly settings: Partial<Omit<DraftItem, "key" | "item">>;
    };

/** `entries` with the one at `from` moved to `to`. */
function moved<Entry>(
  entries: readonly Entry[],
  from: number,
  to: number,
): readonly Entry[] {
  const after = [...entries];
  after.splice(to, 0, ...after.splice(from, 1));
  return after;
}

/** The latest version of each of the items `ids`, as a section takes it. */
function latestOf(ids: readonly string[]): readonly DraftItem[] {
  return ids.map((item) => ({
    key: crypto.randomUUID(),
    item,
    version: undefined,
  }));
}

/** A section without a title that holds the items `ids`. */
export function sectionOf(ids: readonly string[]): DraftSection {
  return {
    key: crypto.randomUUID(),
    title: "",
    qtiIdentifier: "",
    closesBefore: false,
    timeLimit: "",
    instructions: "",
    rules: {},
    passScore: "",
    items: latestOf(ids),
    isShuffled: false,
    select: "",
  };
}

/** The question set `set`, titled `title`, in the place of a section. */
export function sectionOfSet(set: PlacedSet, title: string): DraftSection {
  return { ...sectionOf([]), title, questionSet: set };
}

/** Whether nothing was entered in `section`. */
function isUnused(section: DraftSection): boolean {
  const { closesBefore, rules } = section;
  const empty = { ...sectionOf([]), closesBefore, rules, key: section.key };
  return JSON.stringify(section) === JSON.stringify(empty);
}

/** `draft` with the item `key` moved to `to`, if a section holds it. */
function withItemMoved(draft: Draft, key: string, to: Place): Draft {
  const { sections } = draft;
  const item = sections
    .flatMap(({ items }) => items)
    .find((each) => each.key === key);
  const target = sections[to.section];
  // The items of a question set are those of the set.
  if (
    item === undefined ||
    target === undefined ||
    target.questionSet !== undefined
  ) {
    return draft;
  }
  return {
    ...draft,
    sections: sections.map((section) => {
      const left = section.items.filter((each) => each.key !== key);
      if (section === target) {
        left.splice(to.item, 0, item);
      }
      return section !== target && left.length === section.items.length
        ? section
        : { ...section, items: left };
    }),
  };
}

/**
 * `sections` with the one at `from` moved to `to`. The one that was the
 * first is no longer, so that it now closes the one before if that which took
 * its place did.
 */
function withSectionMoved(
  sections: readonly DraftSection[],
  from: number,
  to: number,
): readonly DraftSection[] {
  const after = moved(sections, from, to);
  const [before] = sections;
  const closesBefore = after[0]?.closesBefore ?? false;
  return after.map((section, index) =>
    section === before && index > 0 && section.closesBefore !== closesBefore
      ? { ...section, closesBefore }
      : section,
  );
}

/**
 * `sections`, where the question sets of each test part have the rules of
 * the one with the key `leading`, or of the first of them: a set brings none,
 * and its test part states them for all.
 */
function withRulesOfSets(
  sections: readonly DraftSection[],
  leading?: string,
): readonly DraftSection[] {
  return partsOf(sections).flatMap((part) => {
    const sets = part.filter(({ questionSet }) => questionSet !== undefined);
    const lead = sets.find(({ key }) => key === leading) ?? sets[0];
    return lead === undefined
      ? part
      : part.map((section) =>
          section.questionSet === undefined || section.rules === lead.rules
            ? section
            : { ...section, rules: lead.rules },
        );
  });
}

/** `draft` after `change`; what a change leaves alone stays the same object. */
export function changed(draft: Draft, change: Change): Draft {
  const { sections } = draft;
  const having = (after: readonly DraftSection[], leading?: string): Draft => ({
    ...draft,
    sections: withRulesOfSets(after, leading),
  });
  const inSection = (
    key: string,
    edit: (section: DraftSection) => DraftSection,
  ): Draft =>
    having(
      sections.map((section) =>
        section.key === key ? edit(section) : section,
      ),
      key,
    );
  const withItem = (key: string) =>
    sections.find(({ items }) => items.some((each) => each.key === key))?.key ??
    "";
  switch (change.kind) {
    case "settings":
      return { ...draft, ...change.settings };
    case "add section":
      return having([
        ...sections,
        { ...sectionOf([]), rules: sections.at(-1)?.rules ?? {} },
      ]);
    case "add question set": {
      const unused = sections.find(isUnused);
      const set = {
        ...sectionOfSet({ id: change.set, version: undefined }, change.title),
        closesBefore: unused?.closesBefore ?? false,
        rules: (unused ?? sections.at(-1))?.rules ?? {},
      };
      return having(
        unused === undefined
          ? [...sections, set]
          : sections.map((section) => (section === unused ? set : section)),
      );
    }
    case "remove section": {
      const left = sections.filter(({ key }) => key !== change.section);
      return having(left.length === 0 ? [sectionOf([])] : left);
    }
    case "return section": {
      const [only] = sections;
      return having(
        sections.length === 1 && only !== undefined && isUnused(only)
          ? [change.section]
          : sections.toSpliced(change.at, 0, change.section),
      );
    }
    case "move section":
      return having(withSectionMoved(sections, change.from, change.to));
    case "section":
      return inSection(change.section, (section) => ({
        ...section,
        ...change.settings,
      }));
    case "add items":
      return inSection(change.section, (section) => ({
        ...section,
        items: [...section.items, ...latestOf(change.items)],
      }));
    case "remove item":
      return inSection(withItem(change.item), (section) => ({
        ...section,
        items: section.items.filter(({ key }) => key !== change.item),
      }));
    case "return item":
      return inSection(change.section, (section) => ({
        ...section,
        items: section.items.toSpliced(change.at, 0, change.item),
      }));
    case "move item":
      return withItemMoved(draft, change.item, change.to);
    case "item":
      return inSection(withItem(change.item), (section) => ({
        ...section,
        items: section.items.map((each) =>
          each.key === change.item ? { ...each, ...change.settings } : each,
        ),
      }));
  }
}

/** The time of `seconds`, if any, as it is entered. */
function timeOf(seconds: number | undefined): string {
  return seconds === undefined ? "" : writtenSeconds(seconds);
}

/** The draft of a question set in a test, titled `title`. */
function setDraftOf(set: SetInTest, title: string): DraftSection {
  return {
    ...sectionOfSet({ id: set.question_set, version: set.version }, title),
    qtiIdentifier: set.qti_identifier ?? "",
    passScore: set.pass_score?.toString() ?? "",
  };
}

/** The draft of a section, as the API returns it. */
function sectionDraftOf(section: WrittenSection): DraftSection {
  return {
    ...sectionOf([]),
    title: section.title,
    qtiIdentifier: section.qti_identifier ?? "",
    timeLimit: timeOf(section.time_limit_seconds),
    instructions: section.instructions ?? "",
    rules: section.rules ?? {},
    passScore: section.pass_score?.toString() ?? "",
    items: section.items.map((each) => ({
      key: crypto.randomUUID(),
      item: each.item,
      version: each.version,
    })),
    isShuffled: section.shuffle,
    select: section.select?.toString() ?? "",
  };
}

/** The titles of the question sets of a test, by their identifiers. */
type SetTitles = ReadonlyMap<string, string>;

/**
 * The draft of the assembly `assembly`, as the API returns it, with the
 * labels `proposed` for what it does not state, whose question sets have the
 * titles `setTitles`.
 */
export function draftOf(
  assembly: Assembly,
  proposed: ProposedLabels,
  setTitles: SetTitles = new Map(),
): Draft {
  const shown = assembly.scores_shown;
  const sections = assembly.parts.flatMap((part) =>
    part.sections.map((stated, index): DraftSection => {
      const section =
        "question_set" in stated
          ? setDraftOf(
              stated,
              setTitles.get(stated.question_set) ?? stated.question_set,
            )
          : sectionDraftOf(stated);
      const held = { ...section, rules: { ...part.rules, ...section.rules } };
      return index > 0
        ? held
        : {
            ...held,
            closesBefore: true,
            part: {
              qtiIdentifier: part.qti_identifier ?? "",
              title: part.title === section.title ? undefined : part.title,
              rules: part.rules ?? {},
            },
          };
    }),
  );
  const [only] = sections;
  return {
    title: assembly.title,
    navigation: assembly.navigation_mode,
    explanations: assembly.explanations_shown,
    timeLimit: timeOf(assembly.time_limit_seconds),
    leastTime: timeOf(assembly.least_time_seconds),
    instructions: assembly.instructions ?? "",
    scale: assembly.score_scale,
    passScore: assembly.pass_score?.toString() ?? "",
    passLabel: assembly.pass_label ?? proposed.passed,
    scoresShown: shown?.each ?? "total",
    totalLabel: shown?.total_label ?? proposed.total,
    withoutTopicLabel: shown?.without_topic_label ?? proposed.withoutTopic,
    sections:
      sections.length === 1 &&
      only?.questionSet === undefined &&
      only?.title === assembly.title
        ? [{ ...only, title: "" }]
        : sections,
  };
}

/** The member of the QTI identifier `identifier`, as entered. */
function identified(identifier: string): object {
  const trimmed = identifier.trim();
  return trimmed === "" ? {} : { qti_identifier: trimmed };
}

/** The scores of `draft` that candidates read. */
function shownScores(draft: Draft): ShownScores {
  const { scoresShown: each, totalLabel, withoutTopicLabel } = draft;
  return {
    total_label: totalLabel,
    ...(each === "total" ? {} : { each }),
    ...(each === "topic"
      ? { without_topic_label: withoutTopicLabel.trim() }
      : {}),
  };
}

/** The member of the time limit `timeLimit`, as entered. */
function limited(timeLimit: string): object {
  return timeLimit.trim() === ""
    ? {}
    : { time_limit_seconds: enteredSeconds(timeLimit) };
}

/** The member of the instructions `markup`. */
function instructed(markup: string): object {
  return isBlank(markup) ? {} : { instructions: markup };
}

/**
 * The member of those of `rules` that are others than `inherited`, of a test
 * that takes answers one by one if `isSingle`.
 */
function ruled(rules: Rules, isSingle: boolean, inherited: Rules = {}): object {
  const whole = { ...USUAL_RULES, ...rules };
  const before = { ...USUAL_RULES, ...inherited };
  const stated = (Object.keys(USUAL_RULES) as (keyof Rules)[]).filter(
    (rule) =>
      whole[rule] !== before[rule] &&
      (isSingle || !OF_SINGLE_ANSWERS.has(rule)),
  );
  return stated.length === 0
    ? {}
    : {
        rules: Object.fromEntries(stated.map((rule) => [rule, whole[rule]])),
      };
}

/** The member of the least score `passScore`, as entered. */
function passing(passScore: string): object {
  return passScore.trim() === ""
    ? {}
    : { pass_score: enteredPoints(passScore) };
}

/** What a request states of what `section` gives of its items. */
function given({
  isShuffled,
  select,
}: Pick<DraftSection, "isShuffled" | "select">): object {
  return {
    ...(isShuffled ? { shuffle: true } : {}),
    ...(select.trim() === "" ? {} : { select: enteredNumber(select) }),
  };
}

/** What a request states of an item. */
function sentItem({ item, version }: DraftItem): object {
  return { item, ...(version === undefined ? {} : { version }) };
}

/** The title of `section` in `draft`: that of the test where it has none. */
function titleOf(draft: Draft, { title }: DraftSection): string {
  return title.trim() === "" && draft.sections.length === 1
    ? draft.title
    : title;
}

/** What a request states of `section` of `draft`, in a part with the rules `ofPart`. */
function sentSection(
  draft: Draft,
  section: DraftSection,
  ofPart: Rules,
): object {
  const { questionSet } = section;
  const scored = {
    ...identified(section.qtiIdentifier),
    ...passing(section.passScore),
  };
  if (questionSet !== undefined) {
    const { id, version } = questionSet;
    return {
      question_set: id,
      ...(version === undefined ? {} : { version }),
      ...scored,
    };
  }
  return {
    title: titleOf(draft, section),
    ...scored,
    ...limited(section.timeLimit),
    ...instructed(section.instructions),
    ...ruled(section.rules, takesSingleAnswers(draft), ofPart),
    items: section.items.map(sentItem),
    ...given(section),
  };
}

/** What a request states of the test part of `sections` in `draft`. */
function sentPart(draft: Draft, sections: readonly DraftSection[]): object {
  const [first] = sections;
  const kept = sections.find(({ part }) => part !== undefined)?.part;
  const set = sections.find(({ questionSet }) => questionSet !== undefined);
  const rules = set?.rules ?? kept?.rules ?? {};
  return {
    title: kept?.title ?? (first && titleOf(draft, first)),
    ...identified(kept?.qtiIdentifier ?? ""),
    ...ruled(rules, takesSingleAnswers(draft)),
    sections: sections.map((section) => sentSection(draft, section, rules)),
  };
}

/** The body of the request that assembles a test from `draft`, or revises it. */
export function assemblyOf(draft: Draft): object {
  return {
    title: draft.title,
    navigation_mode: draft.navigation,
    explanations_shown: draft.explanations,
    ...limited(draft.timeLimit),
    ...(draft.leastTime.trim() === ""
      ? {}
      : { least_time_seconds: enteredSeconds(draft.leastTime) }),
    ...instructed(draft.instructions),
    scores_shown: shownScores(draft),
    score_scale: draft.scale,
    ...passing(draft.passScore),
    ...(hasPassScore(draft) ? { pass_label: draft.passLabel.trim() } : {}),
    parts: partsOf(draft.sections).map((part) => sentPart(draft, part)),
  };
}

/**
 * The pointer of each section and item of `draft` in the request it is sent
 * as, by its key, so that a refusal stays with what it names wherever the
 * author moves it.
 */
export function pointersOf(draft: Draft): ReadonlyMap<string, string> {
  return new Map(
    partsOf(draft.sections).flatMap((part, partIndex) =>
      part.flatMap((section, index) => {
        const pointer = `/parts/${String(partIndex)}/sections/${String(index)}`;
        return [
          [section.key, pointer] as const,
          ...section.items.map(
            (item, place) =>
              [item.key, `${pointer}/items/${String(place)}`] as const,
          ),
        ];
      }),
    ),
  );
}

/**
 * The draft of a question set of `section`: a test of it alone, so that its
 * items are added, moved, and removed as those of a section are.
 */
export function draftOfSet(section: DraftSection): Draft {
  return {
    ...newDraft({ total: "", passed: "", withoutTopic: "" }, [section]),
    // Only a test asks what its questions give at most.
    scale: "points",
  };
}

/** The section of `set`, as the API returns a question set. */
export function sectionOfStored(set: QuestionSet): DraftSection {
  return {
    ...sectionOf([]),
    title: set.title,
    instructions: set.instructions ?? "",
    items: set.items.map(({ item, version }) => ({
      key: crypto.randomUUID(),
      item,
      version,
    })),
    isShuffled: set.shuffle,
    select: set.select?.toString() ?? "",
  };
}

/** The body of the request that stores `section` as a question set. */
export function questionSetOf(section: DraftSection): object {
  return {
    title: section.title,
    ...instructed(section.instructions),
    items: section.items.map(sentItem),
    ...given(section),
  };
}

/** What the API answers of a test or a question set that was stored. */
export interface StoredVersion {
  readonly id: string;
  readonly version: number;
}

/** `draft` as a change of `stored`, an earlier state of it. */
export function changeOf(
  draft: Draft,
  { id: content, version }: StoredVersion,
): Draft {
  return { ...draft, changes: { content, version } };
}
