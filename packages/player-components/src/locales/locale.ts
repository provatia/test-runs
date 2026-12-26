/**
 * The words of the player and its components in one language: those of
 * English, whose names and shape every other language has.
 */
import type { ToggledSupport } from "../accessibility/toggled-supports.js";
import type { ENGLISH_BREAKS } from "./breaks-english.js";
import type { ENGLISH_DISPLAY } from "./display-english.js";
import type { ENGLISH_EDITING } from "./editing-english.js";
import type { ENGLISH_STRINGS } from "./english.js";
import type { ENGLISH_FINAL_ANSWER } from "./final-answer-english.js";
import type { ENGLISH_HIGHLIGHTS } from "./highlights-english.js";
import type { ENGLISH_LATER } from "./later-english.js";
import type { ENGLISH_PART_SCHEDULE } from "./part-schedule-english.js";
import type { ENGLISH_RECORDING } from "./recording-english.js";

/**
 * The numbers of the first and the last question of an item, which are the
 * same where it is one question.
 */
export interface QuestionNumbers {
  readonly first: number;
  readonly last: number;
}

/** A unit in which the player says how long the candidate waits. */
export type TimeUnit = "minute" | "second";

/**
 * The name of each support that has a `<provatia-support-toggle>` or a catalog
 * card, as a noun: that of the toggle, and of the note in which the item
 * renderer presents the content of the card.
 */
export type SupportStrings = Readonly<
  Record<ToggledSupport | "high-contrast", string>
>;

/** The words of "Display", in which a candidate chooses size and colours. */
export type DisplayStrings = typeof ENGLISH_DISPLAY;

/** The words of the components that `loadLaterComponents` loads. */
export type LaterStrings = typeof ENGLISH_LATER;

/** The words of the recording interaction, which records a spoken answer. */
export type RecordingStrings = typeof ENGLISH_RECORDING;

/** The words of what the schedule of test parts tells the candidate. */
export type PartScheduleStrings = typeof ENGLISH_PART_SCHEDULE;

/** The words of breaks. */
export type BreakStrings = typeof ENGLISH_BREAKS;

/** The words of highlights and notes. */
export type HighlightStrings = typeof ENGLISH_HIGHLIGHTS;

/** The words of the controls of a written answer kept in its box. */
export type EditingStrings = typeof ENGLISH_EDITING;

/** The words of the confirmation of a final answer. */
export type FinalAnswerStrings = typeof ENGLISH_FINAL_ANSWER;

/**
 * The interface strings of the player and its components, which a
 * {@link Locale} holds in one language. Those that may be left out load with
 * what first shows them, in the language of the locale.
 */
export type Strings = typeof ENGLISH_STRINGS & {
  readonly supports?: SupportStrings;
  readonly display?: DisplayStrings;
  readonly later?: LaterStrings;
  readonly recording?: RecordingStrings;
  readonly partSchedule?: PartScheduleStrings;
  readonly breaks?: BreakStrings;
  readonly highlights?: HighlightStrings;
  readonly editing?: EditingStrings;
  readonly finalAnswer?: FinalAnswerStrings;
};

/**
 * The interface strings in one language, which the player and each
 * component take as their `locale`. A host supplies its own for a language
 * the packages do not ship, or to reword one they do.
 *
 * @example
 * ```ts
 * import type { Locale } from "@provatia/player-components";
 * import { ENGLISH } from "@provatia/player-components/locales";
 *
 * const BRITISH_SCHOOL: Locale = {
 *   language: "en-GB",
 *   strings: {
 *     ...ENGLISH.strings,
 *     navigation: { ...ENGLISH.strings.navigation, endTest: "Finish the paper" },
 *   },
 * };
 * console.log(BRITISH_SCHOOL.strings.navigation.endTest);
 * ```
 */
export interface Locale {
  /** The language of the strings, as a BCP 47 language tag, such as `id`. */
  readonly language: string;
  readonly strings: Strings;
}
