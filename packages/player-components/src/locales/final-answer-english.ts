/** The words of the confirmation of a final answer in English. */
export const ENGLISH_FINAL_ANSWER = {
  notice:
    "The first answer you confirm is final: choose an option, then confirm it.",
  /** Names the control by the option's text, or by its place where it has none. */
  confirm: (option: string | number) =>
    typeof option === "string"
      ? `Confirm “${option}” as your final answer`
      : `Confirm option ${String(option)} as your final answer`,
  final: "Your answer is final.",
};
