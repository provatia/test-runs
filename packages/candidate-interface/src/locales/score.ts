/**
 * The strings of a score, in each language, as a result, the score board, and
 * a score report show it.
 */
import type { Language } from "./locale.ts";

/** The English strings of a score. */
const ENGLISH = {
  /** Name an outcome to which the test gives no label. */
  score: "Score",
  passed: "Passed",
  of: (maximum: string) => `of ${maximum}`,
  onScale: (minimum: string, maximum: string) =>
    `on a scale from ${minimum} to ${maximum}`,
  yes: "Yes",
  no: "No",
};

/** The strings of a score, by language. */
export const SCORE_STRINGS: Readonly<Record<Language, typeof ENGLISH>> = {
  en: ENGLISH,
  id: {
    score: "Skor",
    passed: "Lulus",
    of: (maximum) => `dari ${maximum}`,
    onScale: (minimum, maximum) => `pada skala ${minimum} sampai ${maximum}`,
    yes: "Ya",
    no: "Tidak",
  },
};
