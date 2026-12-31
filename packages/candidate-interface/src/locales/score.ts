/**
 * The strings of a score, in each language, as a result, the score board, and
 * a score report show it.
 */
import type { Language } from "./locale.ts";

const ENGLISH = {
  /** Names an outcome to which the test gives no label. */
  score: "Score",
  passed: "Passed",
  of: (maximum: string) => `of ${maximum}`,
  onScale: (minimum: string, maximum: string) =>
    `on a scale from ${minimum} to ${maximum}`,
  /** After the two before. */
  toPass: (least: string) => `(${least} to pass)`,
  yes: "Yes",
  no: "No",
};

export const SCORE_STRINGS: Readonly<Record<Language, typeof ENGLISH>> = {
  en: ENGLISH,
  id: {
    score: "Skor",
    passed: "Lulus",
    of: (maximum) => `dari ${maximum}`,
    onScale: (minimum, maximum) => `pada skala ${minimum} sampai ${maximum}`,
    toPass: (least) => `(batas lulus ${least})`,
    yes: "Ya",
    no: "Tidak",
  },
};
