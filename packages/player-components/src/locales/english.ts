import type { ResponseConstraint } from "@provatia/kernel-client";

import type { Locale, QuestionNumbers } from "./locale.js";

/** `count` things, each named `one`: "1 minute", "2 minutes". */
export function counted(count: number, one: string): string {
  return `${String(count)} ${one}${count === 1 ? "" : "s"}`;
}

/** The numbers of a question, or of the questions of an item. */
function numbers({ first, last }: QuestionNumbers): string {
  return first === last ? String(first) : `${String(first)} to ${String(last)}`;
}

/** `word`, for a question, with its number: "question 11", "questions 11 to 20". */
function numbered(
  word: "Question" | "question",
  place: QuestionNumbers,
): string {
  return `${word}${place.first === place.last ? "" : "s"} ${numbers(place)}`;
}

/** The question of the numbers or the title `place`, or one the page does not know. */
function question(place: QuestionNumbers | string | undefined): string {
  return typeof place === "object"
    ? numbered("question", place)
    : place === undefined
      ? "an earlier question"
      : `“${place}”`;
}

/**
 * The words of the player and its components in English, whose names and
 * shape every other language has. A comment stands where a word does not tell
 * its use.
 */
export const ENGLISH_STRINGS = {
  navigation: {
    /** Names the region that holds the moves. */
    label: "Move between questions",
    previous: "Back",
    next: "Next",
    /** Opens the page before the end, with what is still open. */
    check: "Review",
    endTestPart: "Go to the next part",
    endTest: "End the test",
  },
  /** One for each state of the save indicator, as short as it can be. */
  save: {
    saving: "Saving",
    kept: "On this device",
    saved: "Saved",
    unsaved: "Not saved",
  },
  notices: {
    noReturn: "Once you go on from a question, you cannot come back to it.",
    offline:
      "You are offline. Keep answering this question: your answers are kept on this device, and sent when the network is back.",
    offlineUnstored:
      "You are offline, and this device could not keep your last answer. Leave this page open until it is saved.",
    offlineTimeUp:
      "The time is up by this page's clock, and you are offline. Answers not saved by then count only if you get time back. Do not leave yet: find a network now, or go on from another device. The test may be going on without this page.",
    offlineMove:
      "You are offline. The question opens by itself when the network is back. Your answers are kept on this device.",
    offlineEnd:
      "You are offline. The test ends as soon as the network is back: leave the page open until then. Your answers are kept on this device.",
    slow: "This takes longer than usual. Leave the page open: it goes on by itself.",
    unloaded:
      "The next page did not load. Check your network, then reload this page: your answers are kept on this device.",
    /** The kernel cannot take what was sent for now. */
    unavailable:
      "The test is busy for a moment. Leave the page open: your answers are kept on this device, and everything goes on by itself shortly.",
    unavailableUnstored:
      "The test is busy for a moment, and this device could not keep your last answer. Leave this page open until it is saved.",
    unavailableTimeUp:
      "The time is up by this page's clock, and the test is busy. Answers not saved by then count only if you get time back. Leave the page open: it goes on by itself.",
    /**
     * The operator has suspended the tenant, of which the candidate is told
     * no reason, but whom to ask.
     */
    tenantSuspended:
      "The service behind this test is suspended for now, while any time limit runs on. Leave the page open: your answers are kept on this device, and sent once the service is back. Ask whoever gave you the test what to do.",
    tenantSuspendedUnstored:
      "The service behind this test is suspended for now, while any time limit runs on, and this device could not keep your last answer. Leave this page open until it is saved, and ask whoever gave you the test what to do.",
    online: "You are back online, and everything is saved.",
    /** The connection is back, and the kernel lacks an answer. */
    onlineUnsaved: "You are back online.",
    /** `time` is a duration in the words of the language, here and below. */
    timeLeft: (time: string) =>
      `${time} left. When the time is up, you need not press anything: every saved answer is kept.`,
    /** Names a question within a sentence, by its numbers. */
    question: (place: QuestionNumbers) => numbered("question", place),
    /** `units` names parts of the test, or a question, here and below. */
    timeLeftFor: (time: string, units: string) => `${time} left for ${units}.`,
    /** Before what is left, where it changed otherwise than by passing. */
    moreTime: "You have more time now.",
    lessTime: "You have less time now.",
    ended: (units: string) =>
      `The time for ${units} is up. What you had saved there is kept.`,
    unsaved: {
      closed: (place?: QuestionNumbers | string) =>
        `Your last change to ${question(place)} was not saved, because the question had already closed. What was saved before is kept.`,
      ended: (place?: QuestionNumbers | string) =>
        `Your last change to ${question(place)} did not arrive before the end, and was not saved. What was saved before is kept.`,
      /** Where the end came while the device was offline. */
      unconfirmed: (place?: QuestionNumbers | string) =>
        `Your last change to ${question(place)} was not confirmed as saved before the end. If it was not saved, it does not count.`,
      elsewhere: (place?: QuestionNumbers | string) =>
        `Your last change to ${question(place)} was not saved, because the question was also answered on another device or in another window. What was saved there is kept.`,
      other: (place?: QuestionNumbers | string) =>
        `Your last change to ${question(place)} was not saved. Give it again.`,
      comment: (place?: QuestionNumbers | string) =>
        `What you last wrote in your comment on ${question(place)} was not saved.`,
      commentElsewhere: (place?: QuestionNumbers | string) =>
        `What you last wrote in your comment on ${question(place)} was not saved, because the comment was also changed on another device or in another window. What was saved there is kept.`,
    },
    invalid:
      "This answer needs a change before you go on. What to change stands beside it.",
    held: "Answer this question first.",
    offlineCheck:
      "You are offline. Your answer is checked as soon as the network is back: leave the page open until then. It is kept on this device.",
    endAfterMinimumTime: (time: string) =>
      `You can end the test in ${time}, not before. Until then, you can go on with your answers.`,
    partAfterMinimumTime: (time: string) =>
      `You can go to the next part in ${time}, not before. Until then, you can go on with your answers.`,
    moveAfterMinimumTime: (time: string) =>
      `You can go on in ${time}, not before.`,
    /** Once the minimum time has passed. */
    endAllowed: "You can end the test now.",
    partAllowed: "You can go to the next part now.",
    moveAllowed: "You can go on now.",
    unsent: (place?: QuestionNumbers | string) =>
      `Your last answer to ${question(place)} could not be sent. Give it again before you go on.`,
    suspended:
      "Paused. Your answers are kept, and you can go on here as soon as the pause is over.",
    /** While the kernel lacks an answer or a comment. */
    suspendedUnsent:
      "Paused. Your last change is not saved yet. Leave this page open until it is: it is sent by itself, once the pause is over at the latest.",
    /** Beside a pause, which does not stop that time. */
    closes: (time: string) => `The test closes for everyone in ${time}.`,
    resumed: "The pause is over. You can go on.",
  },
  item: {
    /** Names the region of the question, which its number begins. */
    region: "Question",
    /** Names the region of what several questions are about. */
    stimuli: "Passage",
    timeCounts: "The time you spend on this question counts towards its score.",
    unloaded:
      "Part of this question cannot be shown. Check your network, and try again. If it stays so, go on, and tell whoever gave you the test.",
    retry: "Try again",
    formulaLoading: "(formula loading…)",
    /** Stands beneath a table, a formula, or a program that is cut off. */
    wide: "There is more to the side. Scroll sideways to read it.",
  },
  /** Shown with the fields of a text, an inline choice, and a slider. */
  answer: {
    /** Names a field whose content gives it no name. */
    label: "Answer",
    /** Names the gap at `place` among the `count` of the question so. */
    place: (place: number, count: number) =>
      `Answer ${String(place)} of ${String(count)}`,
    /**
     * The first option of an inline choice, which stands for no choice,
     * where the content gives no `data-prompt`.
     */
    choose: "Choose an answer",
    /** Announces a field of a value that shows no answer recorded. */
    none: "No answer",
    /**
     * Take back an answer that another only replaces, and give it again, each
     * with what is then told.
     */
    clear: "Clear my answer",
    cleared: "Your answer is cleared.",
    restore: "Bring my answer back",
    restored: "Your answer is back.",
    /**
     * Beside a field for a number: how it is written, and in its place, of a
     * text that is written otherwise, that it is not saved.
     */
    number: "Write a number as in 1500 or 3.7.",
    notNumber:
      "Not saved yet: write the number alone, as in 1500 or 3.7, without a unit or a mark for thousands.",
    /** `example` is a number in the base that the field takes. */
    notWhole: (example: string) =>
      `Not saved yet: write a whole number in its digits alone, as in ${example}.`,
    twoNumbers: (whole: string, decimal: string) =>
      `Not saved yet: this can mean ${whole} or ${decimal}. Write one of the two.`,
  },
  /**
   * Shown beside an interaction, by the kernel's code for the constraint that
   * the response breaks, or for the maximum the component refused to pass,
   * where the item's content declares no message of its own.
   */
  constraints: {
    min_choices: "Choose more answers.",
    max_choices: "No more answers can be chosen.",
    min_associations: "Match more choices.",
    max_associations: "No more choices can be matched.",
    match_min: "Some choices need more matches.",
    match_max: "A choice is matched more often than it may be.",
    required_gap: "Fill every gap that needs an answer.",
    min_strings: "Write more answers.",
    max_strings: "Write fewer answers.",
    pattern_mask: "This answer is not in the form asked for.",
    min_plays: "Play the media before you go on.",
  } satisfies Record<ResponseConstraint, string>,
  choice: {
    /**
     * Describes a checkbox by its choice's place among the choices, which a
     * radio button's group gives by itself.
     */
    place: (place: number, count: number) =>
      `${String(place)} of ${String(count)}`,
  },
  order: {
    up: "Up",
    down: "Down",
    left: "Left",
    right: "Right",
    add: "Add",
    remove: "Remove",
    choices: "Choices",
    answer: "Order",
    /** Told once `choice` stands at `place` of the order of `count`. */
    placed: (choice: string, place: number, count: number) =>
      `${choice}, ${String(place)} of ${String(count)}`,
    /** Beneath an order as it is presented, and the control that takes it. */
    untouched: "This order is not your answer yet.",
    take: "Answer with this order",
    taken: "This order is your answer.",
  },
  association: {
    pairs: "Pairs",
    /**
     * Joins the two choices of a pair where it is read aloud, as "Mercury with
     * Mars", so that two names of several words stay apart.
     */
    joint: "with",
    remove: "Remove",
    /** Refuses a pair that the match groups of the two choices forbid. */
    unpairable: "These cannot be paired.",
    /**
     * Refuses a further pair of a choice whose `match-max` leaves no room, or
     * a pair that is made already; `others` lists what it is matched with. It
     * begins with a word of its own, since the first word of a sentence sets
     * its direction, and the choice may be Arabic.
     */
    matched: (choice: string, others: string) =>
      `The choice “${choice}” is already matched with ${others}.`,
  },
  gapMatch: {
    choices: "Choices",
    empty: "Empty gap",
    /** Refuses a choice that fills as many gaps as it may. */
    usedUp: "This choice is already used.",
    /** Said to a screen reader as a press on a gap takes `choice` out of it. */
    takenOut: (choice: string) => `“${choice}” taken out.`,
  },
  /** Shown with the points the candidate places on an image. */
  point: {
    /** Comes before the coordinates of a point. */
    label: "Point",
    remove: "Remove",
    /**
     * Said to a screen reader as the arrow keys move the cursor over an image
     * `width` wide and `height` high.
     */
    at: (x: number, width: number, y: number, height: number) =>
      `${String(x)} of ${String(width)} across, ${String(y)} of ${String(height)} down.`,
    /** Said to a screen reader. */
    placed: "Point placed.",
    removed: "Point removed.",
    keys: "The arrow keys move the cursor, by ten with Shift; Enter or the space bar places a point at the cursor, or removes the point there.",
  },
  upload: {
    choose: "Choose a file",
    reading: "Reading the file",
    chosen: "Chosen:",
    refused: "This type of file is not accepted.",
    tooLarge: (megabytes: number) =>
      `This file is larger than ${String(megabytes)} MB, the most that can be sent.`,
    unreadable: "This file cannot be read.",
  },
  drawing: {
    keys: "The arrow keys move the pen, by ten with Shift; Enter or the space bar adds a point to the line, and Escape ends it.",
    endLine: "End the line",
    takeBack: "Take back the last line",
    takenBack: "The last line is taken back.",
    loading: "The drawing is loading.",
  },
  endAttempt: {
    /** Names the button of an interaction that gives no `title`. */
    label: "Submit this answer",
  },
  /** Shown by the counter of an extended text interaction. */
  counter: {
    left: (count: number) => `${counted(count, "character")} left`,
    over: (count: number) => `${counted(count, "character")} over`,
    characters: (count: number) => counted(count, "character"),
    words: (count: number) => counted(count, "word"),
    hide: "Hide the count",
    show: "Show the count",
  },
  media: {
    play: "Play",
    pause: "Pause",
    rewind: "Restart",
    /** Comes before the count of the plays. */
    plays: "Plays",
    /**
     * Labels the list of a video's caption tracks, and names a track that
     * states no language, followed by its place in the list.
     */
    captions: "Captions",
    captionsOff: "Off",
    /** Turns the descriptions of a video on and off, shown and announced. */
    audioDescription: "Description",
    /** Of media that was to start by itself, and the browser refused. */
    refused: "This did not start by itself. Press Play.",
    unloaded:
      "This could not be loaded. Check your network, and press Play again.",
    /** Of media that is there, as where the device has nothing to hear it by. */
    unplayable:
      "This could not be played. Check that headphones or speakers are connected, and press Play again.",
    volume: "Volume",
  },
  portableCustom: {
    /**
     * Names the frame that shows the interaction by its place, counted from 1,
     * among the portable custom interactions of its item, so that the frames
     * of an item have names of their own.
     */
    frame: (place: number) => `Answer ${String(place)}`,
    /** Told once the frame is closed, which hides it from a screen reader. */
    answer: (text: string) => `Your answer: ${text}`,
    /** Shown where the interaction gives no message of its own. */
    invalid: "This answer is not valid.",
    unanswered:
      "This answer could not be checked. Look at it once more, then go on.",
    unreadable:
      "This answer could not be read, and is not saved. Answer again. If it stays so, go on, and tell whoever gave you the test.",
    silent:
      "This part of the question has not started. Wait a moment. If it stays so, go on, and tell whoever gave you the test.",
  },
  progress: {
    place: (place: QuestionNumbers, last: number) =>
      `${numbered("Question", place)} of ${String(last)}`,
    /**
     * The numbers in the list of questions, whose name for them, `question`,
     * holds these words, so that a person who controls by voice can say what
     * they see.
     */
    numbers,
    /** The place where the word for a question is not shown. */
    shortPlace: (place: QuestionNumbers, last: number) =>
      `${numbers(place)} of ${String(last)}`,
    list: "Questions",
    loading: "The list of questions is loading.",
    unloaded:
      "The list of questions did not load. Check your network, and press again.",
    unanswered:
      "The list of questions did not load. Check your network, then reload this page: your answers are kept on this device.",
    answered: (answered: number, count: number) =>
      `${String(answered)} of ${String(count)} answered`,
    /** Shown beside the place, as short as the narrowest screen asks. */
    tally: (answered: number, unanswered: number) =>
      `${String(answered)} answered, ${String(unanswered)} not`,
    question: (place: QuestionNumbers) => numbered("Question", place),
    /** `labels` are those of the choices, listed in the locale's words. */
    answeredWith: (labels: string) => `answered with ${labels}`,
    states: {
      answered: "answered",
      unanswered: "not answered",
      flagged: "flagged",
    },
    flag: "Flag",
  },
  timers: {
    label: (times: string) => `Time left: ${times}`,
    /** Names the time left in the whole test, beside that of a part. */
    whole: "In all",
    /** Names the test part of `number` where it declares no title. */
    part: (number: number) => `Part ${String(number)}`,
    hide: "Hide the time",
    show: "Show the time",
    /** Stands between the hours, the minutes, and the seconds. */
    separator: ":",
  },
  toolbar: {
    label: "Tools",
    highlight: "Highlight",
  },
  readAloud: {
    start: "Read the question aloud",
    startFeedback: "Read the feedback aloud",
    stop: "Stop reading",
    noVoice: (language?: string) =>
      `This device has no voice ${language === undefined ? "to read aloud with" : `for ${language}`}. Tell whoever gave you the test.`,
  },
  masking: {
    masked: (place: number) => `Choice ${String(place)}, hidden`,
    reveal: (place: number) => `Show choice ${String(place)}`,
  },
  cards: {
    download: (file: string) => `Download ${file}`,
    downloadFailed: (file: string) =>
      `The file “${file}” could not be downloaded. Try again.`,
    /** The label of a term, which the content marks with its own language. */
    glossary: (term: Node): (string | Node)[] => ["Definition of ", term],
  },
  player: {
    /** The page gives no base URL or no candidate session token. */
    noAttempt: "There is no test to show here.",
    /** The attempt awaits a stage of an adaptive section. */
    awaitingStage:
      "The next question is being chosen. It appears here by itself.",
    /** Follows `awaitingStage` where the time of the test rests meanwhile. */
    timeRests: "Your time stands still.",
    /** Follows both once the stage is late. */
    lateStage:
      "This takes longer than it should. Leave this page open, and tell whoever gave you the test.",
    /** The question may not be reviewed, and its last attempt is over. */
    handedIn: "This question is handed in, and is not shown again.",
    opening:
      "Your test is opening. If this lasts, check your network: it opens by itself once the network is back.",
    /** By the kernel's name of what ended the attempt. */
    over: {
      ended: "Done.",
      time_limit_elapsed: "Your time is up.",
      terminated: "Your test was ended.",
      delivery_ended: "Time is up for everyone.",
      section_cut_short: "Your test ended early because of a failure.",
    },
    allSaved: "All your answers are saved.",
    sending: "Your last answer is still being sent. Leave this page open.",
  },
};

/**
 * The English locale, which the player shows where it ships none of the
 * languages asked for. `loadLocale` loads it with a part of its own; a
 * module of the host's build takes it from
 * `@provatia/player-components/locales`.
 */
export const ENGLISH: Locale = { language: "en", strings: ENGLISH_STRINGS };
