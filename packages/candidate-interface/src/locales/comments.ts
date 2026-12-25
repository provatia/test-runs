/**
 * The strings of markers' comments on a result, in each language, apart
 * from those of the candidate pages, which the score board and the lookup
 * page of score reports load too.
 */
import type { Language } from "./locale.ts";

/** The English strings of a marker's comment. */
const ENGLISH = {
  /** Where the question has no number. */
  comment: "The marker's comment",
  commentOn: (question: string) =>
    `The marker's comment on question ${question}`,
  correctedSince: "The score was corrected after this comment was written.",
};

/** The strings of markers' comments, by language. */
export const COMMENT_STRINGS: Readonly<Record<Language, typeof ENGLISH>> = {
  en: ENGLISH,
  id: {
    comment: "Komentar penilai",
    commentOn: (question) => `Komentar penilai untuk soal ${question}`,
    correctedSince: "Skornya dikoreksi setelah komentar ini ditulis.",
  },
};
