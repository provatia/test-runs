/**
 * The label and the text of a value of an outcome, alike on the result pages,
 * the score board, and the lookup page of score reports.
 */
import { numberOf } from "@provatia/kernel-client";
import type { CandidateOutcome, QtiValue } from "@provatia/platform-client";
import { html, type TemplateResult } from "lit";

import type { Language } from "../locales/locale.ts";
import { AMONG, SCORE_STRINGS } from "../locales/score.ts";

/**
 * The label the test gives an outcome, in no stated language, or else the
 * locale's word for whether the candidate passed, or for the score.
 */
export function outcomeLabel(
  { identifier, label }: Pick<CandidateOutcome, "identifier" | "label">,
  strings: (typeof SCORE_STRINGS)[Language],
): TemplateResult | string {
  if (label !== undefined) {
    return html`<span lang="">${label}</span>`;
  }
  return identifier === "PASS" ? strings.passed : strings.score;
}

/** What the test declares of the values of an outcome. */
type Range = Pick<CandidateOutcome, "maximum" | "minimum" | "pass_score">;

/**
 * What a value of an outcome is measured by: its maximum, or both ends of a
 * scale that does not begin at 0; nothing where the test declares no maximum.
 */
export function rangeOf(
  { minimum, maximum }: Range,
  language: Language,
): string | undefined {
  const strings = SCORE_STRINGS[language];
  const number = new Intl.NumberFormat(language);
  if (maximum === undefined) {
    return undefined;
  }
  return minimum === undefined
    ? strings.of(number.format(maximum))
    : strings.onScale(number.format(minimum), number.format(maximum));
}

/**
 * What stands behind a value of an outcome: its range, and the least value
 * that passes where it asks for one, such as "of 10 (6 to pass)"; empty
 * where it has neither.
 */
export function measureOf(outcome: Range, language: Language): string {
  const { pass_score: least } = outcome;
  const asked =
    least === undefined
      ? undefined
      : SCORE_STRINGS[language].toPass(
          new Intl.NumberFormat(language).format(least),
        );
  return [rangeOf(outcome, language), asked].join(" ").trim();
}

/**
 * As {@link measureOf}, with how many candidates a standardised score
 * compares, which the score board does not hold.
 */
export function measureAmong(
  outcome: Pick<CandidateOutcome, "compared_with"> & Range,
  language: Language,
): string {
  const { compared_with: compared } = outcome;
  const among =
    compared === undefined
      ? undefined
      : AMONG[language](
          compared,
          new Intl.NumberFormat(language).format(compared),
        );
  return [measureOf(outcome, language), among].join(" ").trim();
}

/** Whether `value` is NULL, that of a score which never came. */
export function isNull(value: QtiValue | undefined): boolean {
  return value !== undefined && "base" in value && value.base === null;
}

/** The text of the single value `value` holds, in `language`. */
export function shownValue(value: QtiValue, language: Language): string {
  const number = numberOf(value);
  if (number !== undefined) {
    return new Intl.NumberFormat(language).format(number);
  }
  const [held] =
    "base" in value && value.base !== null ? Object.values(value.base) : [];
  if (typeof held === "boolean") {
    return SCORE_STRINGS[language][held ? "yes" : "no"];
  }
  // A point, a pair, or a duration is written as the binding writes it.
  return Array.isArray(held)
    ? held.join(" ")
    : typeof held === "string" || typeof held === "number"
      ? String(held)
      : "";
}
