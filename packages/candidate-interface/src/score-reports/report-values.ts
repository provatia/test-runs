/**
 * The values of a score report as its pages show them, the report a
 * candidate prints and the lookup page alike: times in the browser's time
 * zone, named beside them, which its PDF document prints too, and what
 * staff wrote and the candidate's name in a language nobody stated, which
 * an empty `lang` says.
 */
import type { CandidateOutcome } from "@provatia/platform-client";
import { html, type TemplateResult } from "lit";

import type { Language } from "../locales/locale.ts";
import { REPORT_STRINGS } from "../locales/report.ts";
import { SCORE_STRINGS } from "../locales/score.ts";
import { shownValue } from "../page/outcome-value.ts";
import { valueList } from "../page/value-list.ts";

/** What a report shows, as both endpoints give it while it is issued. */
export interface ShownReport {
  readonly organization_name: string;
  readonly examination_title: string;
  readonly name: string;
  /** The candidate's reference, which the lookup does not give. */
  readonly reference?: string;
  readonly entry_number: number;
  readonly completed_at: string;
  readonly outcomes: readonly CandidateOutcome[];
  readonly issued_at: string;
}

/** The time zone of the browser, which the report's times are shown in. */
export function zone(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone;
}

/** The day of `instant` in the browser's time zone, which it names. */
function shownDate(instant: string, language: Language): string {
  const date = new Intl.DateTimeFormat(language, { dateStyle: "long" });
  return REPORT_STRINGS[language].inZone(
    date.format(new Date(instant)),
    zone(),
  );
}

/** `instant` in the browser's time zone, which it names. */
export function shownInstant(instant: string, language: Language): string {
  const time = new Intl.DateTimeFormat(language, {
    dateStyle: "long",
    timeStyle: "short",
    hourCycle: "h23",
  });
  return REPORT_STRINGS[language].inZone(
    time.format(new Date(instant)),
    zone(),
  );
}

/** The value of `outcome`, of its maximum where it has one. */
function valueOf(
  { value, maximum }: CandidateOutcome,
  language: Language,
): string {
  const words = SCORE_STRINGS[language];
  const shown = value === undefined ? "–" : shownValue(value, language, words);
  return maximum === undefined
    ? shown
    : `${shown} ${words.of(new Intl.NumberFormat(language).format(maximum))}`;
}

/**
 * The values of `report`, each under its label, in the order its pages
 * show them, and whether staff wrote the value, or it is the candidate's
 * name.
 */
function detailsOf(
  report: ShownReport,
  language: Language,
): readonly (readonly [string, string, boolean])[] {
  const words = REPORT_STRINGS[language];
  return [
    [words.organization, report.organization_name, true],
    [words.examination, report.examination_title, true],
    [words.name, report.name, true],
    ...(report.reference === undefined
      ? []
      : [[words.reference, report.reference, true] as const]),
    [words.entryNumber, String(report.entry_number), false],
    [words.completed, shownDate(report.completed_at, language), false],
  ];
}

/** `text` written by staff, or the candidate's name, in no stated language. */
function written(text: string): TemplateResult {
  return html`<span lang="">${text}</span>`;
}

/** What `report` shows: its values, its outcomes, and when it was issued. */
export function reportValues(
  language: Language,
  report: ShownReport,
): TemplateResult {
  const words = REPORT_STRINGS[language];
  return html`${valueList(
      detailsOf(report, language).map(([label, value, isWritten]) => [
        label,
        isWritten ? written(value) : value,
      ]),
    )}
    <h2>${words.scores}</h2>
    ${valueList(
      report.outcomes.map((outcome) => [
        outcome.label === undefined
          ? SCORE_STRINGS[language].score
          : written(outcome.label),
        valueOf(outcome, language),
      ]),
    )}
    <p>${`${words.issued}: ${shownInstant(report.issued_at, language)}`}</p>`;
}
