import { counted } from "./english.js";

/** The words of the components that no first question needs, in English. */
export const ENGLISH_LATER = {
  check: {
    /** One of the two numbers may be none; a question may count in both. */
    open: (unanswered: number, flagged: number) => {
      if (unanswered === 0) {
        return `${counted(flagged, "question")} flagged`;
      }
      const open = `${counted(unanswered, "question")} not answered`;
      return flagged === 0 ? open : `${open}, ${String(flagged)} flagged`;
    },
    complete: "Every question is answered",
    /**
     * Heads the page asked for while more questions follow, in a part that has
     * no list of them.
     */
    early: "More questions follow",
    /** Heads the page asked for while a CAT engine may present another. */
    mayFollow: "More questions may follow",
    /** Where only a move from an earlier question asks for them. */
    earlier: (next: string) =>
      `To see them, open an earlier question and choose “${next}” there.`,
    /** Heads the page of a part whose questions cannot be opened again. */
    last: "This was the last question",
    lastUnanswered: "You have not answered this question",
    openQuestion: "Open",
    final: "Once you end, you cannot change your answers.",
    finalEarly:
      "If you end now, they stay unanswered, and you cannot change your answers.",
    finalPart: "After that, you cannot come back to these questions.",
    waits:
      "You can end once every question is answered. If you do not know an answer, give the one you think best.",
    /** Without the advice, since a wrong answer may cost points. */
    waitsOrTime:
      "You can end once every question is answered. The test also ends by itself when the time is up.",
    goOn: "Go on without an answer",
    back: "Back to the questions",
    /** Stands in a part that has no list of its questions. */
    backToLast: "Back to the question",
  },
  comment: {
    label: "Your comment on this question",
    save: "Save comment",
    saved: "Comment saved",
    tooLong: "This comment is too long to save.",
    refused: "The comment could not be saved.",
  },
  submission: {
    check: "Check my answer",
    left: (checks: number) => `Tries left: ${String(checks)}`,
    /** Before the only try, or the last. */
    last: "You can check it once. After that, your answer can no longer be changed.",
    /**
     * While the answer that stands is checked, and the control waits for
     * another, with as many `checks` left as there may be.
     */
    again: (checks: number | undefined) =>
      `Change your answer to check it again.${checks === undefined ? "" : ` Tries left: ${String(checks)}`}`,
    lastAgain:
      "Change your answer to check it once more. After that, it can no longer be changed.",
    final: "Your answer can no longer be changed.",
    checked: "Your answer is checked.",
    /** Where the candidate changed it while it was checked. */
    checkedBefore:
      "The answer you had before you changed it is checked, not the new one.",
    notChecked:
      "Your answer was not checked, because the test was paused first.",
    /** Of a button of the question, such as one that shows a hint. */
    notDone:
      "What you asked for did not come, because the test was paused first.",
  },
  feedback: {
    label: "Feedback",
    close: "Continue",
    readAloud: "Read the feedback aloud",
  },
  review: {
    notOpened: "Not opened",
    /** Stands for a question that the test keeps out of the review. */
    notShown: "Not shown here",
    response: "Your answer",
    correct: "Correct answer",
    /** Of an answer of the candidate that is the correct one. */
    right: "Your answer, correct",
    explanation: "Explanation",
    /** In the place of what is right, once the question does not count. */
    annulled: "This question was annulled: everyone has its points.",
    /** Stands above the questions while the score of one is awaited. */
    awaitingMarks:
      "Some answers are still to be marked, so this page may change.",
    /** In the place of a score that is still awaited. */
    awaitsMark: "Awaiting a mark",
    score: (score: number, maximum?: number) =>
      `Score: ${score.toLocaleString("en")}${maximum === undefined ? "" : ` of ${maximum.toLocaleString("en")}`}`,
  },
};
