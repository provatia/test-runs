import type { FinalAnswerStrings } from "./locale.js";

/** The words of the confirmation of a final answer in Indonesian. */
export const INDONESIAN_FINAL_ANSWER: FinalAnswerStrings = {
  notice:
    "Jawaban pertama yang Anda konfirmasi bersifat final: pilih satu opsi, lalu konfirmasikan.",
  confirm: (option) =>
    typeof option === "string"
      ? `Konfirmasi “${option}” sebagai jawaban final`
      : `Konfirmasi opsi ke-${String(option)} sebagai jawaban final`,
  final: "Jawaban Anda sudah final.",
};
