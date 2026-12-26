/**
 * What the closed rows of a test and of its sections say of what holds
 * (`specs/platform/staff-interface/tests` "Form of a test from scratch").
 */
import { enteredSeconds } from "../../../language/entered-number.ts";
import { sentenceCase } from "../../../language/sentence-case.ts";
import type { Language } from "../../../locales/locale.ts";
import type { ItemBankStrings } from "../../../locales/part-strings.ts";
import { shownDuration } from "../../../time/shown.ts";
import { isBlank } from "../question/words.ts";
import {
  type Draft,
  type DraftSection,
  hasOtherRules,
  needsAnswers,
  type Rules,
  scoresShownBy,
  takesSingleAnswers,
  USUAL_RULES,
} from "./draft.ts";

type Words = ItemBankStrings["assembly"];

/** `facts` that are not empty, as one sentence. */
function sentenceOf(facts: readonly string[], language: Language): string {
  return sentenceCase(facts.filter(Boolean).join(", "), language);
}

/** A time as it is entered, in words where it is one. */
function saidTime(entered: string, language: Language): string {
  const seconds = enteredSeconds(entered);
  return typeof seconds === "number"
    ? shownDuration(seconds, language)
    : seconds;
}

/** What a section of `held` items gives, `select` of them where it is stated. */
function given(
  select: string,
  held: number,
  isShuffled: boolean,
  { said }: Words,
): readonly string[] {
  return [
    select.trim() === "" ? said.givenAll : said.givenSome(select.trim(), held),
    isShuffled ? said.shuffled : said.inThisOrder,
  ];
}

/** What a question set gives, as its row or its page says it. */
export function saidGiven(
  select: string,
  held: number,
  isShuffled: boolean,
  words: Words,
  language: Language,
): string {
  return sentenceOf(given(select, held, isShuffled, words), language);
}

/** The settings of the test `draft`. */
export function saidOfTest(
  draft: Draft,
  { said }: Words,
  language: Language,
): string {
  const { passScore, leastTime } = draft;
  return sentenceOf(
    [
      said.navigations[draft.navigation],
      said.scoreScales[draft.scale],
      passScore.trim() === "" ? "" : said.passScore(passScore.trim()),
      said.scoresOf[scoresShownBy(draft)],
      takesSingleAnswers(draft) ? said.explained : "",
      leastTime.trim() === ""
        ? ""
        : said.leastTime(saidTime(leastTime, language)),
      isBlank(draft.instructions) ? "" : said.instructed,
    ],
    language,
  );
}

/** Those of `rules` that are not usual, of a test `draft`. */
function saidRules(
  rules: Rules,
  draft: Pick<Draft, "explanations">,
  { said }: Words,
): readonly string[] {
  const { tries, may_comment: mayComment } = { ...USUAL_RULES, ...rules };
  return [
    ...(takesSingleAnswers(draft)
      ? [
          tries === USUAL_RULES.tries ? "" : said.tries(tries),
          needsAnswers(rules) ? said.complete : "",
        ]
      : []),
    mayComment ? said.commented : "",
    hasOtherRules(rules, draft) ? said.otherRules : "",
  ];
}

/**
 * The settings of `section`, which the test `draft` holds, and which is its
 * first if `isFirst`.
 */
export function saidOfSection(
  section: DraftSection,
  isFirst: boolean,
  draft: Pick<Draft, "explanations">,
  words: Words,
  language: Language,
): string {
  const { said } = words;
  const { timeLimit, passScore } = section;
  return sentenceOf(
    [
      ...(section.questionSet === undefined
        ? given(section.select, section.items.length, section.isShuffled, words)
        : []),
      timeLimit.trim() === "" ? "" : saidTime(timeLimit, language),
      passScore.trim() === "" ? "" : said.passScore(passScore.trim()),
      isBlank(section.instructions) ? "" : said.instructed,
      ...saidRules(section.rules, draft, words),
      !isFirst && section.closesBefore ? said.closesBefore : "",
    ],
    language,
  );
}
