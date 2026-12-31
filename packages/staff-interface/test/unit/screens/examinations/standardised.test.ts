import { expect, test } from "vitest";

import { ENGLISH } from "../../../../src/locales/examinations/english.ts";
import { howStandardised } from "../../../../src/screens/examinations/standardised.ts";

/** `value` with 2 decimals, halves away from zero. */
function rounded(value: number): number {
  return Math.round(Number((value * 100).toFixed(8))) / 100;
}

/** What whoever computes the formula of `said` by hand has. */
function byHand(said: string): number {
  const formula = /as (\S+) \+ (\S+) × \((\S+) − (\S+)\) ÷ (\S+)\. /u;
  const [mean = NaN, deviation = NaN, raw = NaN, center = NaN, spread = NaN] = (
    formula.exec(said) ?? []
  )
    .slice(1)
    .map(Number);
  return rounded(mean + (deviation * (raw - center)) / spread);
}

/** platform/staff-interface/results#Every score computed again by hand */
test.each([
  [10, 59, 6.4576271186440675, 1.4534824796283627],
  [40, 52, 16.692307692307693, 3.1288881137558056],
  [65, 33, 27.272727272727273, 4.158035136737918],
  [100, 33, 48.06060606060606, 4.605263088851605],
])(
  "the formula shown gives each score of 0 to %i points over %i candidates",
  (most, candidates, center, spread) => {
    const scale = {
      method: "standardised",
      target: "PU_STD",
      source: "RAW",
      mean: 500,
      standard_deviation: 100,
    } as const;
    const compared = {
      target: "PU_STD",
      candidates,
      source_mean: center,
      source_standard_deviation: spread,
    };
    const points = Array.from({ length: most + 1 }, (_, raw) => raw);

    const computed = points.map((raw) =>
      byHand(
        howStandardised(scale, compared, ENGLISH.results.cohort, "en", { raw }),
      ),
    );

    expect(computed).toEqual(
      points.map((raw) => rounded(500 + (100 * (raw - center)) / spread)),
    );
  },
);
