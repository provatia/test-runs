/**
 * The values of a score report as its lookup page shows them: times in the
 * browser's time zone, named beside them, as its PDF document prints them,
 * and what staff wrote and the candidate's name in a language nobody stated,
 * which an empty `lang` says.
 */
import type {
  CandidateOutcome,
  LookedUpReport,
} from "@provatia/platform-client";
import { html, nothing, type TemplateResult } from "lit";

import type { Language } from "../locales/locale.ts";
import { REPORT_STRINGS } from "../locales/report.ts";
import { SCORE_STRINGS } from "../locales/score.ts";
import {
  measureAmong,
  outcomeLabel,
  shownValue,
} from "../page/outcome-value.ts";
import { grouped } from "../page/symbols.ts";
import { valueList } from "../page/value-list.ts";

export type IssuedReport = Extract<
  LookedUpReport,
  { readonly state: "issued" }
>;

/** `instant` as `format` writes it, and the time zone it is written in. */
function zoned(instant: string, format: Intl.DateTimeFormat): string {
  const { timeZone } = format.resolvedOptions();
  return `${format.format(new Date(instant))} (${timeZone})`;
}

/** The day of `instant` in the browser's time zone, which it names. */
function zonedDate(instant: string, language: Language): string {
  const format = new Intl.DateTimeFormat(language, { dateStyle: "long" });
  return zoned(instant, format);
}

/** `instant` in the browser's time zone, which it names. */
export function zonedTime(instant: string, language: Language): string {
  const format = new Intl.DateTimeFormat(language, {
    dateStyle: "long",
    timeStyle: "short",
    hourCycle: "h23",
  });
  return zoned(instant, format);
}

/**
 * The value of `outcome`, with its range and the least value that passes, where
 * the test declares them.
 */
function valueOf(outcome: CandidateOutcome, language: Language): string {
  const { value } = outcome;
  const shown = value === undefined ? "–" : shownValue(value, language);
  return `${shown} ${measureAmong(outcome, language)}`.trim();
}

/**
 * The values of `report`, each under its label, in the order shown, and
 * whether staff wrote the value, or it is the candidate's name.
 */
function detailsOf(
  report: IssuedReport,
  language: Language,
): readonly (readonly [string, string, boolean])[] {
  const words = REPORT_STRINGS[language];
  return [
    [words.organization, report.organization_name, true],
    [words.examination, report.examination_title, true],
    [words.name, report.name, true],
    [words.entryNumber, String(report.entry_number), false],
    [words.completed, zonedDate(report.completed_at, language), false],
  ];
}

/** `text` written by staff, or the candidate's name, in no stated language. */
function written(text: string): TemplateResult {
  return html`<span lang="">${text}</span>`;
}

/**
 * What `report` shows: its values, its outcomes, when it was issued, and which
 * one it took the place of.
 */
export function reportValues(
  language: Language,
  report: IssuedReport,
): TemplateResult {
  const words = REPORT_STRINGS[language];
  const { replaces } = report;
  return html`${valueList(
      detailsOf(report, language).map(([label, value, isWritten]) => [
        label,
        isWritten ? written(value) : value,
      ]),
    )}
    <h2>${words.scores}</h2>
    ${valueList(
      report.outcomes.map((outcome) => [
        outcomeLabel(outcome, SCORE_STRINGS[language]),
        valueOf(outcome, language),
      ]),
    )}
    <p>${`${words.issued}: ${zonedTime(report.issued_at, language)}`}</p>
    ${
      replaces === undefined
        ? nothing
        : html`<p>
            ${words.replaces(
              grouped(replaces.number),
              zonedDate(replaces.withdrawn_at, language),
            )}
          </p>`
    }`;
}
