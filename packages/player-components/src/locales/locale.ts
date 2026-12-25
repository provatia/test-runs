import type { ResponseConstraint } from "@provatia/kernel-client";

import type { AppliedSupport } from "../accessibility/active-supports.js";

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
 * The words of the controls of a written answer kept in its box, in one
 * language.
 */
export interface EditingStrings {
  /** Names the controls together. */
  readonly label: string;
  readonly cut: string;
  readonly copy: string;
  readonly paste: string;
  readonly undo: string;
  readonly redo: string;
  /** Tells that text from outside the box cannot be pasted into it. */
  readonly outside: string;
}

/**
 * The name of each support a candidate turns on and off, as a noun, in one
 * language: that of its `<provatia-support-toggle>`, and of the note in which
 * the item renderer presents the content of a catalog card of the support.
 */
export type SupportStrings = Readonly<Record<AppliedSupport, string>>;

/** The words of the confirmation of a final answer, in one language. */
export interface FinalAnswerStrings {
  /** Tells, at the question, that the first option confirmed is final. */
  readonly notice: string;
  /** Confirms the option of the text `option` as the final answer. */
  readonly confirm: (option: string) => string;
  /** Tells that the answer is final. */
  readonly final: string;
}

/**
 * The words of the components that no first question needs, which
 * `loadLaterComponents` loads, in one language.
 */
export interface LaterStrings {
  /** Shown by `<provatia-answer-check>`, the page before the end. */
  readonly check: {
    /**
     * Heads the page that lists questions: how many are not answered, and how
     * many are flagged, answered or not. One of the two may be none.
     */
    readonly open: (unanswered: number, flagged: number) => string;
    /** Heads the page where every question is answered and none flagged. */
    readonly complete: string;
    /**
     * Heads the page asked for while more questions follow, in a part that has
     * no list of them.
     */
    readonly early: string;
    /** Heads the page of a part whose questions cannot be opened again. */
    readonly last: string;
    /** Says that the question on screen, which is the only one, is not answered. */
    readonly lastUnanswered: string;
    /** Opens a question of the list. */
    readonly openQuestion: string;
    /** Says that answers cannot be changed after the end. */
    readonly final: string;
    /** Says so, and that the questions which follow stay unanswered. */
    readonly finalEarly: string;
    /** Says that the questions of the part cannot be opened after it. */
    readonly finalPart: string;
    /**
     * Says, where the end waits for every answer, that the test or the part
     * ends once each question is answered, and by itself when the time is
     * up.
     */
    readonly waits: string;
    /** Goes on from the question on screen, which is not answered. */
    readonly goOn: string;
    /** Goes back to the questions. */
    readonly back: string;
    /** Goes back to the question of a part that has no list of them. */
    readonly backToLast: string;
  };
  /** Shown by `<provatia-comment>`. */
  readonly comment: {
    /** Names the field of the candidate's comment on the item. */
    readonly label: string;
    /** The control that saves the field's text in place of the comment saved. */
    readonly save: string;
    /** Tells that a comment is saved. */
    readonly saved: string;
    /** Tells that the field's text is longer than the kernel keeps. */
    readonly tooLong: string;
    /** Tells that the kernel refused to save the comment. */
    readonly refused: string;
  };
  /** Shown with the feedback the kernel returns, of an item and of the test. */
  readonly feedback: {
    /** Names the region or dialog that shows feedback. */
    readonly label: string;
    /** Closes an item's modal feedback. */
    readonly close: string;
  };
  /** Shown by `<provatia-review>`. */
  readonly review: {
    /** Stands for a question the candidate did not open. */
    readonly notOpened: string;
    /** Stands for a question that the test keeps out of the review. */
    readonly notShown: string;
    /** Heads the item as the candidate answered it. */
    readonly response: string;
    /** Heads the item showing its correct response. */
    readonly correct: string;
    /** Heads the explanation of the question, its feedback. */
    readonly explanation: string;
    /**
     * The item's score, of its maximum where the item declares one,
     * written as the language writes numbers.
     */
    readonly score: (score: number, maximum?: number) => string;
  };
}

/**
 * The words of the recording interaction, which records a spoken answer, in
 * one language.
 */
export interface RecordingStrings {
  /** Tells, before the browser asks, what the microphone is for. */
  readonly asking: string;
  /** Tells that this page cannot record, and what to do. */
  readonly impossible: string;
  /** Tells that the microphone was refused, and how to allow it. */
  readonly refused: string;
  /** Tells that the browser finds no microphone, and what to do. */
  readonly missing: string;
  /** Asks the browser for the microphone again. */
  readonly askAgain: string;
  /** Tells that the preparation starts once the recording is heard. */
  readonly listening: string;
  /** Tells that the preparation starts, and how long it lasts. */
  readonly preparing: (seconds: number) => string;
  /** Tells that the recording starts, and how long it lasts. */
  readonly recording: (seconds: number) => string;
  /** Tells that the answer is recorded. */
  readonly recorded: string;
  /** Tells that no answer was recorded, and none can be any more. */
  readonly unrecorded: string;
  /** Tells that a recording was lost with the page, and starts again. */
  readonly lost: string;
  /** Names the time left of the preparation. */
  readonly preparationLeft: string;
  /** Names the time left of the recording. */
  readonly recordingLeft: string;
}

/**
 * The words of what the schedule of test parts tells the candidate, in
 * one language.
 */
export interface PartScheduleStrings {
  /** Names the test part awaited where it declares no title. */
  readonly untitled: string;
  /** Tells that the part opens at `time`, a time of day. */
  readonly opensAt: (time: string) => string;
  /** Tells the time until it opens, `time` as the clock shows it. */
  readonly left: (time: string) => string;
  /** Tells that its first question appears by itself as it opens. */
  readonly waiting: string;
  /** Tells that the part `part`, by its name, has opened. */
  readonly opened: (part: string) => string;
  /**
   * Tells that `parts`, the names of `count` test parts, closed before the
   * candidate started, and that no time is added for them.
   */
  readonly closedBeforeStart: (parts: string, count: number) => string;
}

/** The words of breaks in one language. */
export interface BreakStrings {
  /** Labels the control that takes a break. */
  readonly take: string;
  /** Labels the control in its place while a break asked for has not started. */
  readonly cancel: string;
  /** Tells that a break asked for has not started, and that the time runs. */
  readonly waiting: string;
  /** Tells in its place that no time of breaks is left. */
  readonly usedUp: string;
  /** Tells that a break ends the recording, which is kept as the answer. */
  readonly endsRecording: string;
  /** Labels the control that goes on recording instead. */
  readonly keepRecording: string;
  /** Labels the control that ends the recording and takes the break. */
  readonly endRecording: string;
  /** Tells that the candidate is on a break, and their time stands still. */
  readonly running: string;
  /** Tells the time of breaks left, `time` as the clock shows it. */
  readonly left: (time: string) => string;
  /** Tells the time until the delivery's end, `time` as the clock shows it. */
  readonly untilEnd: (time: string) => string;
  /** Tells that the last minute of breaks has begun, and what follows it. */
  readonly lastMinute: string;
  /** Tells that the candidate returns once the network is back. */
  readonly offline: string;
  /** Tells that a return is asked for, which the kernel has not answered. */
  readonly returning: string;
  /**
   * Tells that the question opens once the network is back, and that the
   * kernel may have the return already.
   */
  readonly returningOffline: string;
  /** Tells that the break is over, and that the time of the test runs. */
  readonly over: string;
  /** Tells the time left in the test, `time` as the clock shows it. */
  readonly testLeft: (time: string) => string;
  /** Labels the control that returns to the question. */
  readonly return: string;
}

/** The words of highlights and notes in one language. */
export interface HighlightStrings {
  /** Names the item's text while the candidate chooses words in it. */
  readonly choosing: string;
  /** Tells the keys that choose words and highlight them. */
  readonly keys: string;
  /** Tells that the text was highlighted. */
  readonly highlighted: (text: string) => string;
  /** Tells that a highlight was taken off. */
  readonly removed: string;
  /** Tells that no more highlights can be made, as `most` are there. */
  readonly full: (most: number) => string;
  /** Tells that the item has no text to highlight. */
  readonly nothing: string;
  /** Names the control of a highlight, by its text. */
  readonly named: (text: string) => string;
  /** Names the control of a highlight that has a note, by its text. */
  readonly noted: (text: string) => string;
  /** Names the field of a highlight's note. */
  readonly note: string;
  /** Tells that a note is as long as it may be, and how long that is. */
  readonly noteFull: (most: number) => string;
  /** Tells where notes are kept. */
  readonly onDevice: string;
  /** Takes a highlight off, with its note. */
  readonly remove: string;
  /** Closes what is shown of a highlight. */
  readonly close: string;
}

/**
 * The interface strings of the player and its components, which a
 * {@link Locale} holds in one language.
 */
export interface Strings {
  /**
   * Shown by `<provatia-navigation>`, `<provatia-progress>`, and
   * `<provatia-answer-check>`.
   */
  readonly navigation: {
    /** Names the region that holds the moves. */
    readonly label: string;
    /** A move to the previous question. */
    readonly previous: string;
    /** A move to the next question. */
    readonly next: string;
    /** Shows the page that comes before the end, with what is still open. */
    readonly check: string;
    /** Moves out of the test part, to the one that follows. */
    readonly endTestPart: string;
    /** Ends the test, which the kernel then closes. */
    readonly endTest: string;
  };
  /**
   * Shown by the save indicator, one for each of its states, as short as it
   * can be.
   */
  readonly save: {
    /** An answer is on its way to the kernel. */
    readonly saving: string;
    /** An answer is held on the device while there is no connection. */
    readonly kept: string;
    /** The kernel has saved every answer. */
    readonly saved: string;
    /** The kernel refused an answer, or nothing but the page holds it. */
    readonly unsaved: string;
  };
  /** Shown by `<provatia-notices>`. */
  readonly notices: {
    /**
     * Says that a question of a part navigated in linear mode cannot be opened
     * again, which `<provatia-answer-check>` tells too.
     */
    readonly noReturn: string;
    /** There is no connection, and the device keeps the answers. */
    readonly offline: string;
    /** There is no connection, and only the page holds an answer. */
    readonly offlineUnstored: string;
    /** There is no connection, which the move asked for waits for. */
    readonly offlineMove: string;
    /** There is no connection, which the end asked for waits for. */
    readonly offlineEnd: string;
    /** What was asked for is not answered yet, though nothing says why. */
    readonly slow: string;
    /** The page before the end, or before the next question, does not load. */
    readonly unloaded: string;
    /** The kernel cannot take what was sent for now, which waits. */
    readonly unavailable: string;
    /**
     * The operator has suspended the tenant: what was sent waits until it is
     * reinstated, and the time goes on. The candidate is not told why, and is
     * told whom to ask.
     */
    readonly tenantSuspended: string;
    /** The connection is back, and the kernel has saved every answer. */
    readonly online: string;
    /** The connection is back, and the kernel lacks an answer. */
    readonly onlineUnsaved: string;
    /** `minutes` are left before the test ends. */
    readonly minutesLeft: (minutes: number) => string;
    /** `minutes` are left for `units`, the titles of parts of the test. */
    readonly minutesLeftFor: (minutes: number, units: string) => string;
    /** The time of `units`, the titles of parts of the test, is up. */
    readonly ended: (units: string) => string;
    /**
     * An answer was not saved, to the question of the numbers given, or to
     * one whose number the page does not know.
     */
    readonly unsaved: {
      /** The question had closed, as by the end of its time. */
      readonly closed: (numbers?: QuestionNumbers) => string;
      /** The test had ended. */
      readonly ended: (numbers?: QuestionNumbers) => string;
      /** Any other reason. */
      readonly other: (numbers?: QuestionNumbers) => string;
      /** The comment on the question, and no answer, was not saved. */
      readonly comment: (numbers?: QuestionNumbers) => string;
    };
    /** The answer on screen breaks a constraint, which is told beside it. */
    readonly invalid: string;
    /** The question must be answered before going on. */
    readonly held: string;
    /** The test can be ended in `count` of `unit`, and not before. */
    readonly endAfterMinimumTime: (count: number, unit: TimeUnit) => string;
    /** The next part can be opened in `count` of `unit`, and not before. */
    readonly partAfterMinimumTime: (count: number, unit: TimeUnit) => string;
    /** The candidate can go on in `count` of `unit`, and not before. */
    readonly moveAfterMinimumTime: (count: number, unit: TimeUnit) => string;
    /** An answer is not sent, and must be given again before going on. */
    readonly unsent: string;
    /** The attempt is suspended, and takes no input. */
    readonly suspended: string;
  };
  /** Shown by the item renderer for what of an item did not load. */
  readonly item: {
    /** Says that something of the question is missing, and what helps. */
    readonly unloaded: string;
    /** Asks for it again. */
    readonly retry: string;
    /** Stands in a formula's place while its code or its font loads. */
    readonly formulaLoading: string;
  };
  /** Shown with the fields of the text, inline choice, and slider interactions. */
  readonly answer: {
    /** The accessible name of a field whose content gives it none. */
    readonly label: string;
    /** The same of the gap at `place` among the `count` of the question. */
    readonly place: (place: number, count: number) => string;
    /**
     * The first option of an inline choice, which stands for no choice,
     * when the content gives no `data-prompt`.
     */
    readonly choose: string;
    /** Announces a field of a value that shows no answer recorded. */
    readonly none: string;
    /** Tells that a text is not the number asked for, and is not saved. */
    readonly notNumber: string;
    /** Tells that a text is not the whole number asked for. */
    readonly notWhole: string;
  };
  /**
   * Shown beside an interaction, by the kernel's code for the constraint:
   * the message of a constraint the kernel says the response breaks, or of
   * a maximum the component refused to pass, where the item's content
   * declares no message of its own.
   */
  readonly constraints: Readonly<Record<ResponseConstraint, string>>;
  /** Spoken with the checkboxes of a choice interaction. */
  readonly choice: {
    /**
     * Describes a checkbox by its choice's place among the choices, from 1,
     * and their number, which a radio button's group gives by itself.
     */
    readonly place: (place: number, count: number) => string;
  };
  /** Shown by the order interaction and the graphic order interaction. */
  readonly order: {
    /** Moves a choice one place nearer the start. */
    readonly up: string;
    /** Moves a choice one place nearer the end. */
    readonly down: string;
    /** Adds a choice to the order. */
    readonly add: string;
    /** Takes a choice out of the order. */
    readonly remove: string;
    /** Heads the list of the choices not in the order. */
    readonly choices: string;
    /** Heads the candidate's order. */
    readonly answer: string;
  };
  /** Shown by the associate and the graphic associate interaction. */
  readonly association: {
    /** Heads the list of the pairs made. */
    readonly pairs: string;
    /**
     * Joins the two choices of a pair where it is read aloud, as "Mercury
     * with Mars", so that two names of several words stay apart.
     */
    readonly joint: string;
    /** Undoes a pair. */
    readonly remove: string;
    /**
     * Refuses a pair, or a choice placed in a gap, that the match groups
     * forbid, that is made already, or for which a choice's `match-max`
     * leaves no room.
     */
    readonly unpairable: string;
    /** Refuses a choice that takes part as often as it may. */
    readonly usedUp: string;
  };
  /** Shown by the gap match and the graphic gap match interaction. */
  readonly gapMatch: {
    /** Names the group of the choices that fill the gaps. */
    readonly choices: string;
    /** The accessible name of a gap that holds no choice. */
    readonly empty: string;
  };
  /** Shown with the points the candidate places on an image. */
  readonly point: {
    /** Comes before the coordinates of a point placed. */
    readonly label: string;
    /** Removes a point placed. */
    readonly remove: string;
    /** How the keyboard places and removes points on the image. */
    readonly keys: string;
  };
  /** Shown by an upload interaction. */
  readonly upload: {
    /** Opens the browser's choice of a file. */
    readonly choose: string;
    /** Shown while the file chosen is read. */
    readonly reading: string;
    /** Comes before the name of the file chosen. */
    readonly chosen: string;
    /** Tells that a file of a type the interaction refuses was chosen. */
    readonly refused: string;
    /**
     * Tells that the file chosen is larger than `megabytes`, the most the
     * kernel accepts.
     */
    readonly tooLarge: (megabytes: number) => string;
    /** Tells that the browser cannot read the file chosen. */
    readonly unreadable: string;
  };
  /** Shown by a drawing interaction. */
  readonly drawing: {
    /** How the keyboard draws on the canvas. */
    readonly keys: string;
    /** Ends the line of points added one at a time. */
    readonly endLine: string;
    /** Clears every line. */
    readonly clear: string;
    /** Brings back the lines that were cleared. */
    readonly restore: string;
  };
  /** Shown by an end-attempt interaction. */
  readonly endAttempt: {
    /** The button's name where the interaction gives no `title`. */
    readonly label: string;
  };
  /**
   * Shown by the counter of an extended text interaction, each a count with
   * its number written in figures.
   */
  readonly counter: {
    /** How many characters of the expected length remain. */
    readonly left: (count: number) => string;
    /** How many characters the text is past the expected length. */
    readonly over: (count: number) => string;
    /** How many characters are typed. */
    readonly characters: (count: number) => string;
    /** How many words are typed. */
    readonly words: (count: number) => string;
    /** Hides the count. */
    readonly hide: string;
    /** Shows the count again. */
    readonly show: string;
  };
  /**
   * Shown by the controls of a media interaction, and the volume of any
   * audio or video.
   */
  readonly media: {
    /** Starts the media, or resumes it. */
    readonly play: string;
    /** Pauses the media while it plays. */
    readonly pause: string;
    /** Returns the media to its start, which begins another play. */
    readonly rewind: string;
    /** Comes before the count of the plays. */
    readonly plays: string;
    /**
     * Labels the list of a video's caption tracks, and names a track that
     * states no language, followed by its place in the list.
     */
    readonly captions: string;
    /** The choice in the list of caption tracks that shows none. */
    readonly captionsOff: string;
    /** Turns on and off the descriptions of a video, shown and announced. */
    readonly audioDescription: string;
    /** Tells that the media did not load, and what to do. */
    readonly unloaded: string;
    /** Names the control of the volume of an audio or a video. */
    readonly volume: string;
  };
  /** Shown by a portable custom interaction. */
  readonly portableCustom: {
    /**
     * Names the frame that shows the interaction by its place, counted
     * from 1, among the portable custom interactions of its item, so that
     * the frames of an item have names of their own.
     */
    readonly frame: (place: number) => string;
    /**
     * Tells that the interaction's response is invalid, where the
     * interaction gives no message of its own.
     */
    readonly invalid: string;
    /**
     * Tells that the interaction did not answer whether its response is
     * valid, so that the item is not submitted until it is asked for again.
     */
    readonly unanswered: string;
    /** Tells that the interaction gave an answer that cannot be saved. */
    readonly unreadable: string;
    /** Tells that the interaction has not started, though it may yet. */
    readonly silent: string;
  };
  /**
   * Shown by `<provatia-progress>`, `<provatia-answer-check>`,
   * `<provatia-review>`, and the player of `@provatia/player`.
   */
  readonly progress: {
    /**
     * The number of the question on screen, or those of an item of several,
     * and that of the last question of its test part.
     */
    readonly place: (numbers: QuestionNumbers, last: number) => string;
    /** The same without the word for a question, where it is shown. */
    readonly shortPlace: (numbers: QuestionNumbers, last: number) => string;
    /**
     * The numbers in the list of questions, whose name for them, `question`,
     * holds these words, so that a person who controls by voice can say what
     * they see.
     */
    readonly numbers: (numbers: QuestionNumbers) => string;
    /** Names the list of questions. */
    readonly list: string;
    /** Tells that the list asked for is loading, and opens once it has. */
    readonly loading: string;
    /** Tells that it did not load, and what to do. */
    readonly unloaded: string;
    /** Tells that no answer came for it, and to load the page again. */
    readonly unanswered: string;
    /** How many of the `count` questions are answered. */
    readonly answered: (answered: number, count: number) => string;
    /**
     * How many questions are answered, and how many are not, shown beside
     * the place, and read after it, as short as the narrowest screen asks.
     */
    readonly tally: (answered: number, unanswered: number) => string;
    /** A question, by its number, or those of an item of several. */
    readonly question: (numbers: QuestionNumbers) => string;
    /**
     * What a question of the list is that is answered with the choices of
     * the labels `labels`, listed in the locale's words.
     */
    readonly answeredWith: (labels: string) => string;
    /** What a question of the list is. */
    readonly states: {
      readonly answered: string;
      readonly unanswered: string;
      readonly flagged: string;
    };
    /** Flags the question on screen, to come back to it. */
    readonly flag: string;
  };
  /**
   * Shown by `<provatia-timers>`, whose separator `<provatia-part-schedule>`
   * shows too.
   */
  readonly timers: {
    /** Names the times left, `times`, for assistive technology. */
    readonly label: (times: string) => string;
    /** Names the time left in the whole test, beside that of a part. */
    readonly whole: string;
    /** Hides the time. */
    readonly hide: string;
    /** Shows the time again. */
    readonly show: string;
    /** What stands between the hours, the minutes, and the seconds. */
    readonly separator: string;
  };
  /** Shown by `<provatia-toolbar>` and the player of `@provatia/player`. */
  readonly toolbar: {
    /** The accessible name assistive technology reads as the focus enters. */
    readonly label: string;
    /**
     * Highlights the text selected in the item, or, where none is, lets
     * the candidate choose words by the keyboard.
     */
    readonly highlight: string;
  };
  /**
   * The names of the supports, which load with the first toggle or catalog
   * card that shows one in the language of `language` unless given here.
   */
  readonly supports?: SupportStrings;
  /** Shown with an item, and with feedback, while read-aloud is on. */
  readonly readAloud: {
    /** Reads the item aloud. */
    readonly start: string;
    /** Reads the feedback of a dialog or of a test aloud. */
    readonly startFeedback: string;
    /** Stops the reading, while there is one. */
    readonly stop: string;
  };
  /** Shown by a choice interaction while answer masking is on. */
  readonly masking: {
    /** Names a masked choice by its place among the choices, from 1. */
    readonly masked: (place: number) => string;
    /** Reveals the masked choice at this place among the choices, from 1. */
    readonly reveal: (place: number) => string;
  };
  /**
   * The words of highlights and notes, which load with them in the
   * language of `language` unless given here.
   */
  readonly highlights?: HighlightStrings;
  /**
   * The words of the controls of a written answer kept in its box, which
   * load with them in the language of `language` unless given here.
   */
  readonly editing?: EditingStrings;
  /**
   * The words of the confirmation of a final answer, which load with it in
   * the language of `language` unless given here.
   */
  readonly finalAnswer?: FinalAnswerStrings;
  /**
   * The words of the components that no first question needs, which load
   * with them in the language of `language` unless given here.
   */
  readonly later?: LaterStrings;
  /**
   * The words of the recording interaction, which load with it in the
   * language of `language` unless given here.
   */
  readonly recording?: RecordingStrings;
  /**
   * The words of what the schedule of test parts tells the candidate, which
   * load with them in the language of `language` unless given here.
   */
  readonly partSchedule?: PartScheduleStrings;
  /**
   * The words of breaks, which load with the first attempt whose candidate is
   * granted them in the language of `language` unless given here.
   */
  readonly breaks?: BreakStrings;
  /** Shown with the content of the catalog cards the item renderer presents. */
  readonly cards: {
    /** Downloads a file of a card that the player cannot show, by its name. */
    readonly download: (file: string) => string;
    /** Tells that a file of a card could not be downloaded, by its name. */
    readonly downloadFailed: (file: string) => string;
    /**
     * Shows the glossary entry of a term: the label's text around `term`,
     * the term as content marks it with its own language.
     */
    readonly glossary: (term: Node) => (string | Node)[];
  };
  /** Shown by the player of `@provatia/player`. */
  readonly player: {
    /**
     * Tells that the player has no attempt to show, as the page gives it no
     * base URL or no candidate session token.
     */
    readonly noAttempt: string;
    /**
     * Tells the candidate that the next question is not yet available, while
     * the attempt awaits a stage of an adaptive section.
     */
    readonly awaitingStage: string;
    /**
     * Shown while the attempt is being opened for longer than a moment, as
     * without a connection, which the player goes on trying.
     */
    readonly opening: string;
    /** Tells that the attempt is over, by the kernel's name of what ended it. */
    readonly over: {
      /** The candidate ended it. */
      readonly ended: string;
      /** Its time ran out. */
      readonly time_limit_elapsed: string;
      /** A client ended it. */
      readonly terminated: string;
      /** The delivery's end was reached. */
      readonly delivery_ended: string;
    };
    /** Tells that the kernel has saved every answer. */
    readonly allSaved: string;
    /** Tells that an answer is on its way, though the attempt is over. */
    readonly sending: string;
  };
}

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
