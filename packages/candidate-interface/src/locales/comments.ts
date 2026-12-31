/** The strings of markers' comments on a result, in each language. */
import type { Language } from "./locale.ts";

const ENGLISH = {
  /** Where the question has no number. */
  comment: "The marker's comment",
  commentOn: (question: string) =>
    `The marker's comment on question ${question}`,
  correctedSince: "The score was corrected after this comment was written.",
};

export const COMMENT_STRINGS: Readonly<Record<Language, typeof ENGLISH>> = {
  en: ENGLISH,
  id: {
    comment: "Komentar penilai",
    commentOn: (question) => `Komentar penilai untuk soal ${question}`,
    correctedSince: "Skornya dikoreksi setelah komentar ini ditulis.",
  },
};
