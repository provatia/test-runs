import type { FinalAnswerStrings } from "./locale.js";

/** The words of the confirmation of a final answer in English. */
export const ENGLISH_FINAL_ANSWER: FinalAnswerStrings = {
  notice:
    "The first answer you confirm is final: choose an option, then confirm it.",
  confirm: (option) => `Confirm “${option}” as your final answer`,
  final: "Your answer is final.",
};
