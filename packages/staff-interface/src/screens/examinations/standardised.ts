/**
 * How a standardised score is computed, with the mean and the standard
 * deviation of its cohort, so that whoever is asked can compute it again
 * (`specs/platform/cohort-scoring` "Standardised score").
 */
import type {
  CohortScore,
  ComparedScore,
  TestOutcome,
} from "@provatia/platform-client";

import type { Language } from "../../locales/locale.ts";
import type { ExaminationsStrings } from "../../locales/part-strings.ts";

type Words = ExaminationsStrings["results"]["cohort"];

/**
 * The decimals of a mean and a deviation: enough to compute a score again to
 * its 2 decimals. With 5, one score in 50 comes out 0.01 off.
 */
const DECIMALS = 10;

/** `value` with as many decimals as a score is computed again from. */
function inFull(value: number, language: Language): string {
  return new Intl.NumberFormat(language, {
    maximumFractionDigits: DECIMALS,
  }).format(value);
}

/** The mean and the standard deviation of the candidates `compared`. */
export function shownSpread(
  {
    candidates,
    source_mean: mean,
    source_standard_deviation: deviation,
  }: ComparedScore,
  words: Words,
  language: Language,
): string {
  return words.spread(
    candidates,
    mean === undefined ? undefined : inFull(mean, language),
    deviation === undefined ? undefined : inFull(deviation, language),
  );
}

/** By how much two scores of 2 decimals differ at most that are the same. */
const SAME = 0.01;

/**
 * How `score` is computed over the candidates `compared`: from `raw`, the
 * value of its source that one of them has, or else from the source by its
 * identifier, by which it is also called unless it is `named` otherwise.
 */
export function howStandardised(
  { mean, standard_deviation: deviation, source = "" }: CohortScore,
  {
    candidates,
    source_mean: center,
    source_standard_deviation: spread,
  }: ComparedScore,
  words: Words,
  language: Language,
  {
    raw,
    named = source,
  }: { readonly raw?: number; readonly named?: string | undefined } = {},
): string {
  const format = (value: number) => inFull(value, language);
  if (center === undefined || spread === undefined) {
    return words.withoutSpread(named, candidates, format(mean));
  }
  const from = raw === undefined ? source : format(raw);
  const less = `${center < 0 ? "+" : "−"} ${format(Math.abs(center))}`;
  return words.standardised(
    `${format(mean)} + ${format(deviation)} × (${from} ${less}) ÷ ${format(spread)}`,
    named,
    candidates,
    format(center),
    format(spread),
  );
}

/**
 * How the score `held` of one candidate, whose source, `named` so, has the
 * value `raw`, was computed: by `score` over `compared`, or as the `minimum` or
 * the `maximum` that it lay beyond. One that `compared` does not give is of an
 * earlier scale where computations leave the candidate out, as `isLeftOut`
 * says; of any other a computation has ended between the two readings, and
 * nothing is said.
 */
export function howHeld(
  score: CohortScore,
  compared: ComparedScore,
  {
    held,
    raw,
    named,
    isLeftOut,
    minimum = 0,
    maximum,
  }: Pick<TestOutcome, "maximum" | "minimum"> & {
    readonly held: number;
    readonly raw: number;
    readonly named: string | undefined;
    readonly isLeftOut: boolean;
  },
  words: Words,
  language: Language,
): string | undefined {
  const { source_mean: center = raw, source_standard_deviation: spread = 1 } =
    compared;
  const { mean, standard_deviation: deviation } = score;
  const computed = mean + (deviation * (raw - center)) / spread;
  const said = howStandardised(score, compared, words, language, {
    raw,
    named,
  });
  if (Math.abs(computed - held) < SAME) {
    return said;
  }
  const isBound =
    (held === maximum && computed > held) ||
    (held === minimum && computed < held);
  if (isBound) {
    return `${said} ${words.beyond(new Intl.NumberFormat(language).format(held))}`;
  }
  return isLeftOut ? words.ofEarlierScale : undefined;
}
