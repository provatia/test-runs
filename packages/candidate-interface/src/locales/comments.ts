/**
 * The strings of markers' comments on a result, in each language, apart
 * from those of the candidate pages, which the score board and the lookup
 * page of score reports load too.
 */
import type { Language } from "./locale.ts";

/** The strings of a marker's comment. */
export interface CommentStrings {
  /** Names the comment, where the question has no number. */
  readonly comment: string;
  /** Names the comment on the question of a number. */
  readonly commentOn: (question: string) => string;
  /** Says that a score was corrected after the comment. */
  readonly correctedSince: string;
}

/** The strings of markers' comments, by language. */
export const COMMENT_STRINGS: Readonly<Record<Language, CommentStrings>> = {
  en: {
    comment: "The marker's comment",
    commentOn: (question) => `The marker's comment on question ${question}`,
    correctedSince: "The score was corrected after this comment was written.",
  },
  id: {
    comment: "Komentar penilai",
    commentOn: (question) => `Komentar penilai untuk soal ${question}`,
    correctedSince: "Skornya dikoreksi setelah komentar ini ditulis.",
  },
};
