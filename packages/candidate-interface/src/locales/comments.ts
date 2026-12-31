/** The strings of markers' comments on a result, in each language. */
import type { Language } from "./locale.ts";

const ENGLISH = {
  /** Above `count` comments on a question, which may have no number. */
  commentsOn: (count: number, question: string | undefined) =>
    `${count === 1 ? "The marker's comment" : "The markers' comments"}${question === undefined ? "" : ` on question ${question}`}`,
  correctedSince: (count: number) =>
    `The score was corrected after ${count === 1 ? "this comment was" : "these comments were"} written.`,
};

export const COMMENT_STRINGS: Readonly<Record<Language, typeof ENGLISH>> = {
  en: ENGLISH,
  id: {
    commentsOn: (_, question) =>
      `Komentar penilai${question === undefined ? "" : ` untuk soal ${question}`}`,
    correctedSince: () => "Skornya dikoreksi setelah komentar ini ditulis.",
  },
};
