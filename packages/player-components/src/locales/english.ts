import type { Locale, QuestionNumbers } from "./locale.js";

/** `count` things, each named `one`: "1 minute", "2 minutes". */
function counted(count: number, one: string): string {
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

/** The question of the numbers `place`, or one the page does not know. */
function question(place: QuestionNumbers | undefined): string {
  return place === undefined
    ? "an earlier question"
    : numbered("question", place);
}

/**
 * The English locale, which the player shows where it ships none of the
 * languages asked for. `loadLocale` loads it with a part of its own; a
 * module of the host's build takes it from
 * `@provatia/player-components/locales`.
 *
 * @example
 * ```ts
 * import "@provatia/player-components";
 * import { ENGLISH } from "@provatia/player-components/locales";
 *
 * const indicator = document.createElement("provatia-save-indicator");
 * indicator.locale = {
 *   ...ENGLISH,
 *   strings: {
 *     ...ENGLISH.strings,
 *     save: { ...ENGLISH.strings.save, saved: "All saved" },
 *   },
 * };
 * ```
 */
export const ENGLISH: Locale = {
  language: "en",
  strings: {
    navigation: {
      label: "Move between questions",
      previous: "Back",
      next: "Next",
      check: "Review",
      endTestPart: "Go to the next part",
      endTest: "End the test",
    },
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
      offlineMove:
        "You are offline. The question opens by itself when the network is back. Your answers are kept on this device.",
      offlineEnd:
        "You are offline. The test ends as soon as the network is back: leave the page open until then. Your answers are kept on this device.",
      slow: "This takes longer than usual. Leave the page open: it goes on by itself.",
      unloaded:
        "The next page did not load. Check your network, then reload this page: your answers are kept on this device.",
      unavailable:
        "The test is busy for a moment. Leave the page open: your answers are kept on this device, and everything goes on by itself shortly.",
      tenantSuspended:
        "The service behind this test is suspended for now, while any time limit runs on. Leave the page open: your answers are kept on this device, and sent once the service is back. Ask whoever gave you the test what to do.",
      online: "You are back online, and everything is saved.",
      onlineUnsaved: "You are back online.",
      minutesLeft: (minutes) =>
        `${counted(minutes, "minute")} left. When the time is up, you need not press anything: every saved answer is kept.`,
      minutesLeftFor: (minutes, units) =>
        `${counted(minutes, "minute")} left for ${units}.`,
      ended: (units) =>
        `The time for ${units} is up. What you had saved there is kept.`,
      unsaved: {
        closed: (place) =>
          `Your last change to ${question(place)} was not saved, because the question had already closed. What was saved before is kept.`,
        ended: (place) =>
          `Your last change to ${question(place)} arrived after the end, and was not saved. What was saved before is kept.`,
        other: (place) =>
          `Your last change to ${question(place)} was not saved. Give it again.`,
        comment: (place) =>
          `What you last wrote in your comment on ${question(place)} was not saved.`,
      },
      invalid:
        "This answer needs a change before you go on. What to change stands beside it.",
      held: "You cannot go on yet. Answer this question first.",
      endAfterMinimumTime: (count, unit) =>
        `You can end the test in ${counted(count, unit)}, not before. Until then, you can go on with your answers.`,
      partAfterMinimumTime: (count, unit) =>
        `You can go to the next part in ${counted(count, unit)}, not before. Until then, you can go on with your answers.`,
      moveAfterMinimumTime: (count, unit) =>
        `You can go on in ${counted(count, unit)}, not before.`,
      unsent:
        "Your last answer could not be sent. Give it again before you go on.",
      suspended:
        "Paused. Your answers are kept, and you can go on here as soon as the pause is over.",
    },
    item: {
      unloaded:
        "Part of this question cannot be shown. Check your network, and try again. If it stays so, go on, and tell whoever gave you the test.",
      retry: "Try again",
      formulaLoading: "(formula loading…)",
    },
    answer: {
      label: "Answer",
      place: (place, count) => `Answer ${String(place)} of ${String(count)}`,
      choose: "Choose an answer",
      none: "No answer",
      notNumber:
        "This is not a number, so it is not saved. Write a decimal with a point, as in 3.7.",
      notWhole: "This is not a whole number, so it is not saved.",
    },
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
    },
    choice: {
      place: (place, count) => `${String(place)} of ${String(count)}`,
    },
    order: {
      up: "Up",
      down: "Down",
      add: "Add",
      remove: "Remove",
      choices: "Choices",
      answer: "Your order",
    },
    association: {
      pairs: "Your pairs",
      joint: "with",
      remove: "Remove",
      unpairable: "These cannot be paired.",
      usedUp: "This choice is already used.",
    },
    gapMatch: {
      choices: "Choices",
      empty: "Empty gap",
    },
    point: {
      label: "Point",
      remove: "Remove",
      keys: "The arrow keys move the cursor, by ten with Shift; Enter or the space bar places a point at the cursor, or removes the point there.",
    },
    upload: {
      choose: "Choose a file",
      reading: "Reading the file",
      chosen: "Chosen:",
      refused: "This type of file is not accepted.",
      tooLarge: (megabytes) =>
        `This file is larger than ${String(megabytes)} MB, the most that can be sent.`,
      unreadable: "This file cannot be read.",
    },
    drawing: {
      keys: "The arrow keys move the pen, by ten with Shift; the space bar adds a point to the line, and Escape ends it.",
      endLine: "End the line",
      clear: "Clear",
      restore: "Bring the drawing back",
    },
    endAttempt: {
      label: "Submit this answer",
    },
    counter: {
      left: (count) => `${counted(count, "character")} left`,
      over: (count) => `${counted(count, "character")} over`,
      characters: (count) => counted(count, "character"),
      words: (count) => counted(count, "word"),
      hide: "Hide the count",
      show: "Show the count",
    },
    media: {
      play: "Play",
      pause: "Pause",
      rewind: "Restart",
      plays: "Plays",
      captions: "Captions",
      captionsOff: "Off",
      audioDescription: "Description",
      unloaded:
        "This could not be loaded. Check your network, and press Play again.",
      volume: "Volume",
    },
    portableCustom: {
      frame: (place) => `Answer ${String(place)}`,
      invalid: "This answer is not valid.",
      unanswered:
        "This answer could not be checked. Look at it once more, then go on.",
      unreadable:
        "This answer could not be read, and is not saved. Answer again. If it stays so, go on, and tell whoever gave you the test.",
      silent:
        "This part of the question has not started. Wait a moment. If it stays so, go on, and tell whoever gave you the test.",
    },
    progress: {
      place: (place, last) =>
        `${numbered("Question", place)} of ${String(last)}`,
      numbers,
      shortPlace: (place, last) => `${numbers(place)} of ${String(last)}`,
      list: "Questions",
      loading: "The list of questions is loading.",
      unloaded:
        "The list of questions did not load. Check the connection, and press again.",
      unanswered:
        "The list of questions did not load. Check your network, then reload this page: your answers are kept on this device.",
      answered: (answered, count) =>
        `${String(answered)} of ${String(count)} answered`,
      tally: (answered, unanswered) =>
        `${String(answered)} answered, ${String(unanswered)} not`,
      question: (place) => numbered("Question", place),
      answeredWith: (labels) => `answered with ${labels}`,
      states: {
        answered: "answered",
        unanswered: "not answered",
        flagged: "flagged",
      },
      flag: "Flag",
    },
    timers: {
      label: (times) => `Time left: ${times}`,
      whole: "In all",
      hide: "Hide the time",
      show: "Show the time",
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
    },
    masking: {
      masked: (place) => `Choice ${String(place)}, hidden`,
      reveal: (place) => `Show choice ${String(place)}`,
    },
    cards: {
      download: (file) => `Download ${file}`,
      downloadFailed: (file) => `${file} could not be downloaded. Try again.`,
      glossary: (term) => ["Definition of ", term],
    },
    player: {
      noAttempt: "There is no test to show here.",
      awaitingStage:
        "The next question is being chosen. It appears here by itself.",
      opening:
        "Your test is opening. If this lasts, check your network: it opens by itself once the network is back.",
      over: {
        ended: "Done.",
        time_limit_elapsed: "Your time is up.",
        terminated: "Your test was ended.",
        delivery_ended: "Time is up for everyone.",
      },
      allSaved: "All your answers are saved.",
      sending: "Your last answer is still being sent. Leave this page open.",
    },
  },
};
