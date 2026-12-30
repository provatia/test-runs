/** A test, or a question set, as an author edits it, and its changes. */
import type { Assembly } from "@provatia/platform-client";

/** An item of a section. */
export interface DraftItem {
  /** Tells the item from its like, since a test may take one twice. */
  readonly key: string;
  /** Its identifier in the item bank. */
  readonly item: string;
  /** The version taken, or `undefined` for the latest when it is sent. */
  readonly version: number | undefined;
}

/** A section that a test states itself. */
export type WrittenSection = Exclude<
  Assembly["parts"][number]["sections"][number],
  { readonly question_set: string }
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
  /**
   * What the test that is revised states of the test part it is of, which
   * keeps that while it keeps one of its sections.
   */
  readonly part?: {
    readonly qtiIdentifier: string;
    /** Its title, where it says more than those of its sections. */
    readonly title: string | undefined;
    readonly rules: Rules;
  };
  /** The time limit, as `enteredSeconds` reads it; empty for none. */
  readonly timeLimit: string;
  /** The markup of what candidates read with each item, empty for none. */
  readonly instructions: string;
  /**
   * Its rules, those its test part states for it included. A question set
   * stands under those of `rulesIn`.
   */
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

/**
 * What candidates read: whether they passed alone, the total, or a score of
 * each of these too.
 */
export type ScoresShown =
  | "passed"
  | "total"
  | NonNullable<NonNullable<Assembly["scores_shown"]>["each"]>;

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
  /**
   * The label by which candidates read whether they passed; empty for their
   * own language's.
   */
  readonly passLabel: string;
  /**
   * The scores chosen for candidates to read; `undefined` for a test without
   * a pass mark that states none, whose total is labelled in their language.
   */
  readonly scoresShown: ScoresShown | undefined;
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
  readonly withoutTopic: string;
}

/**
 * A test without a title, which holds `sections`, gone through freely, with
 * its explanations after it and its score out of 100.
 */
export function newDraft(
  { total, withoutTopic }: ProposedLabels,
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
    passLabel: "",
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

/** Whether `section` is a question set. */
function isSet({ questionSet }: DraftSection): boolean {
  return questionSet !== undefined;
}

/**
 * The rules that hold in `section`, one of `sections`: its own, but in a
 * question set those of the first set of its test part. A set brings none, so
 * the part states them for all of its sets.
 */
export function rulesIn(
  sections: readonly DraftSection[],
  section: DraftSection,
): Rules {
  const together = isSet(section)
    ? partsOf(sections).find((part) => part.includes(section))
    : undefined;
  return (together?.find(isSet) ?? section).rules;
}

/** Whether `draft`, or a section of it, has a least score to pass with. */
export function hasPassScore(
  draft: Pick<Draft, "passScore" | "sections">,
): boolean {
  return [draft, ...draft.sections].some(
    ({ passScore }) => passScore.trim() !== "",
  );
}

/**
 * The scores that candidates of `draft` read: the total where nothing is
 * chosen, or only whether they passed a test that has no pass mark any more.
 */
export function scoresShownBy(draft: Draft): ScoresShown {
  const { scoresShown = "total" } = draft;
  return scoresShown === "passed" && !hasPassScore(draft)
    ? "total"
    : scoresShown;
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
  /** Puts back a section that was removed from `before`, where it stood. */
  | {
      readonly kind: "return section";
      readonly section: DraftSection;
      readonly before: readonly DraftSection[];
    }
  /** Has the section at `from` and the one beside it at `to` change places. */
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
 * `sections`, of which the one at `at` and the next have changed places. Where
 * candidates cannot go back stays between the same places, so that a move the
 * other way gives back what was.
 */
function withNextMoved(
  sections: readonly DraftSection[],
  at: number,
): readonly DraftSection[] {
  const [first, second] = sections.slice(at, at + 2);
  return first === undefined || second === undefined
    ? sections
    : sections.toSpliced(
        at,
        2,
        { ...second, closesBefore: first.closesBefore },
        { ...first, closesBefore: second.closesBefore },
      );
}

/**
 * `sections` without the one with the key `removed`, where the next of its test
 * part begins the part if that did.
 */
function withoutSection(
  sections: readonly DraftSection[],
  removed: string,
): readonly DraftSection[] {
  const at = sections.findIndex(({ key }) => key === removed);
  const beginsPart = sections[at]?.closesBefore ?? false;
  return sections.flatMap((section, index) =>
    index === at
      ? []
      : index === at + 1 && beginsPart
        ? { ...section, closesBefore: true }
        : section,
  );
}

/** `sections`, where the question sets of the test part of `set` have `rules`. */
function withRulesOfSets(
  sections: readonly DraftSection[],
  set: string,
  rules: Rules,
): readonly DraftSection[] {
  return partsOf(sections).flatMap((part) =>
    part.some((section) => section.key === set && isSet(section))
      ? part.map((section) =>
          isSet(section) ? { ...section, rules } : section,
        )
      : part,
  );
}

/** `draft` after `change`; what a change leaves alone stays the same object. */
export function changed(draft: Draft, change: Change): Draft {
  const { sections } = draft;
  const having = (after: readonly DraftSection[]): Draft => ({
    ...draft,
    sections: after,
  });
  const inSection = (
    key: string,
    edit: (section: DraftSection) => DraftSection,
  ): Draft =>
    having(
      sections.map((section) =>
        section.key === key ? edit(section) : section,
      ),
    );
  const last = sections.at(-1);
  /** The rules of the last section, with which one after it begins. */
  const rulesOfLast = last === undefined ? {} : rulesIn(sections, last);
  const withItem = (key: string) =>
    sections.find(({ items }) => items.some((each) => each.key === key))?.key ??
    "";
  switch (change.kind) {
    case "settings":
      return { ...draft, ...change.settings };
    case "add section":
      return having([...sections, { ...sectionOf([]), rules: rulesOfLast }]);
    case "add question set": {
      const unused = sections.find(isUnused);
      const set = {
        ...sectionOfSet({ id: change.set, version: undefined }, change.title),
        closesBefore: unused?.closesBefore ?? false,
        rules: unused?.rules ?? rulesOfLast,
      };
      return having(
        unused === undefined
          ? [...sections, set]
          : sections.map((section) => (section === unused ? set : section)),
      );
    }
    case "remove section": {
      const left = withoutSection(sections, change.section);
      return having(left.length === 0 ? [sectionOf([])] : left);
    }
    case "return section": {
      const { section, before } = change;
      const next = before[before.indexOf(section) + 1];
      // An empty one stands in the place of the only section.
      const others =
        before.length === 1 && sections.every(isUnused) ? [] : sections;
      return having(
        next !== undefined && others.some(({ key }) => key === next.key)
          ? others.flatMap((each) =>
              each.key === next.key
                ? [section, { ...each, closesBefore: next.closesBefore }]
                : each,
            )
          : [...others, section],
      );
    }
    case "move section":
      return having(withNextMoved(sections, Math.min(change.from, change.to)));
    case "section": {
      const { section: key, settings } = change;
      const after = inSection(key, (section) => ({ ...section, ...settings }));
      return settings.rules === undefined
        ? after
        : having(withRulesOfSets(after.sections, key, settings.rules));
    }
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

/**
 * The draft of a question set of `section`: a test of it alone, so that its
 * items are added, moved, and removed as those of a section are.
 */
export function draftOfSet(section: DraftSection): Draft {
  return {
    ...newDraft({ total: "", withoutTopic: "" }, [section]),
    // Only a test asks what its questions give at most.
    scale: "points",
  };
}

/** What the API answers of a test or a question set that was stored. */
export interface StoredVersion {
  readonly id: string;
  readonly version: number;
}

/** `draft` as a change of `stored`, an earlier state of it. */
export function asChangeOf(
  draft: Draft,
  { id: content, version }: StoredVersion,
): Draft {
  return { ...draft, changes: { content, version } };
}
