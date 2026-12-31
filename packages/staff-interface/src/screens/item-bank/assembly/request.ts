/**
 * The request that stores a draft, and the draft of what the API returns: a
 * test and a question set, with the place of each section and item in the
 * request, by which the API names what it refuses.
 */
import type { Assembly, QuestionSet } from "@provatia/platform-client";

import { hasUnreadFormula } from "../question/words.ts";
import {
  enteredNumber,
  enteredPoints,
  enteredSeconds,
  writtenDecimal,
  writtenSeconds,
} from "../../../language/entered-number.ts";
import type { Contents } from "../listed.ts";
import { isBlank } from "../question/words.ts";
import { ownTitle } from "../sections.ts";
import {
  type Draft,
  type DraftItem,
  type DraftSection,
  hasPassScore,
  partsOf,
  type ProposedLabels,
  type Rules,
  scoresShownBy,
  sectionOf,
  sectionOfSet,
  takesSingleAnswers,
  USUAL_RULES,
  type WrittenSection,
} from "./draft.ts";

/** A question set in a test part, as the API states it. */
type SetInTest = Extract<
  Assembly["parts"][number]["sections"][number],
  { readonly question_set: string }
>;

/**
 * The rules that hold nobody where the answers of a test are sent together,
 * which the API therefore refuses there.
 */
const OF_SINGLE_ANSWERS: ReadonlySet<string> = new Set<keyof Rules>([
  "tries",
  "may_skip",
  "may_be_incomplete",
]);

/** The time of `seconds`, if any, as it is entered. */
function timeOf(seconds: number | undefined): string {
  return seconds === undefined ? "" : writtenSeconds(seconds);
}

/** The draft of a question set in a test, titled `title`. */
function setDraftOf(set: SetInTest, title: string): DraftSection {
  return {
    ...sectionOfSet({ id: set.question_set, version: set.version }, title),
    qtiIdentifier: set.qti_identifier ?? "",
    passScore: writtenDecimal(set.pass_score),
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
    passScore: writtenDecimal(section.pass_score),
    items: section.items.map((each) => ({
      key: crypto.randomUUID(),
      item: each.item,
      version: each.version,
    })),
    isShuffled: section.shuffle,
    select: section.select?.toString() ?? "",
  };
}

/**
 * The draft of the assembly `assembly`, as the API returns it, with the
 * labels `proposed` for what it does not state, whose question sets have the
 * titles that `contents` gives them.
 */
export function draftOf(
  assembly: Assembly,
  proposed: ProposedLabels,
  contents: Contents = new Map(),
): Draft {
  const shown = assembly.scores_shown;
  const sections = assembly.parts.flatMap((part) => {
    const drafts = part.sections.map((stated) =>
      "question_set" in stated
        ? setDraftOf(
            stated,
            contents.get(stated.question_set)?.title ?? stated.question_set,
          )
        : sectionDraftOf(stated),
    );
    const ofPart = {
      qtiIdentifier: part.qti_identifier ?? "",
      title: ownTitle(
        part.title,
        drafts.map(({ title }) => title),
      ),
      rules: part.rules ?? {},
    };
    return drafts.map((section, index): DraftSection => ({
      ...section,
      rules: { ...part.rules, ...section.rules },
      closesBefore: index === 0,
      part: ofPart,
    }));
  });
  const [only] = sections;
  const passScore = writtenDecimal(assembly.pass_score);
  const unstated = hasPassScore({ passScore, sections }) ? "passed" : undefined;
  return {
    title: assembly.title,
    navigation: assembly.navigation_mode,
    explanations: assembly.explanations_shown,
    timeLimit: timeOf(assembly.time_limit_seconds),
    leastTime: timeOf(assembly.least_time_seconds),
    instructions: assembly.instructions ?? "",
    scale: assembly.score_scale,
    passScore,
    passLabel: assembly.pass_label ?? "",
    scoresShown: shown === undefined ? unstated : (shown.each ?? "total"),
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

/**
 * The member of the scores that candidates of `draft` read. Without it they
 * read only whether they passed, or, of a test without a pass mark, the total,
 * labelled in their language.
 */
function shownScores(draft: Draft): object {
  const each = scoresShownBy(draft);
  if (
    each === "passed" ||
    (draft.scoresShown === undefined && !hasPassScore(draft))
  ) {
    return {};
  }
  return {
    scores_shown: {
      total_label: draft.totalLabel,
      ...(each === "total" ? {} : { each }),
      ...(each === "topic"
        ? { without_topic_label: draft.withoutTopicLabel.trim() }
        : {}),
    },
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

/** What a request states of the test parts of `draft`. */
function sentParts(draft: Draft): readonly object[] {
  const stated = new Set<string>();
  return partsOf(draft.sections).map((sections) => {
    // Of a test part that was parted, the first keeps what the test states.
    const kept = sections.find(
      ({ part }) => part !== undefined && !stated.has(part.qtiIdentifier),
    )?.part;
    stated.add(kept?.qtiIdentifier ?? "");
    const title = kept?.title;
    const set = sections.find(({ questionSet }) => questionSet !== undefined);
    const rules = set?.rules ?? kept?.rules ?? {};
    return {
      ...(title === undefined ? {} : { title }),
      ...identified(kept?.qtiIdentifier ?? ""),
      ...ruled(rules, takesSingleAnswers(draft)),
      sections: sections.map((section) => sentSection(draft, section, rules)),
    };
  });
}

/** The body of the request that assembles a test from `draft`, or revises it. */
export function assemblyOf(draft: Draft): object {
  const passLabel = draft.passLabel.trim();
  return {
    title: draft.title,
    navigation_mode: draft.navigation,
    explanations_shown: draft.explanations,
    ...limited(draft.timeLimit),
    ...(draft.leastTime.trim() === ""
      ? {}
      : { least_time_seconds: enteredSeconds(draft.leastTime) }),
    ...instructed(draft.instructions),
    ...shownScores(draft),
    score_scale: draft.scale,
    ...passing(draft.passScore),
    ...(hasPassScore(draft) && passLabel !== ""
      ? { pass_label: passLabel }
      : {}),
    parts: sentParts(draft),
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
 * The pointers of the instructions of `draft` that hold a formula that cannot
 * be read, which the API would store as it is written.
 */
export function unreadInstructions(draft: Draft): readonly string[] {
  const pointers = pointersOf(draft);
  return [
    { pointer: "", instructions: draft.instructions },
    ...draft.sections.map(({ key, instructions }) => ({
      pointer: pointers.get(key) ?? "",
      instructions,
    })),
  ].flatMap(({ pointer, instructions }) =>
    hasUnreadFormula(instructions) ? [`${pointer}/instructions`] : [],
  );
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
