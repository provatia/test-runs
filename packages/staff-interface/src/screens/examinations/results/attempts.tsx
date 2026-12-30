/**
 * An attempt of an entry as a row, as the results of an examination and
 * those of a candidate show it: its score, or why it has none, whether its
 * entry is withdrawn, whether it was terminated or a rescoring left a score
 * of it, the entry's rank where it is ranked by the attempt, and the entry's
 * score reports.
 */
import { numberOf } from "@provatia/kernel-client";
import type {
  ListedReport,
  ResultOfAttempt,
  ResultsOfEntry,
  TestOutcome,
} from "@provatia/platform-client";
import { type ReactNode, useMemo } from "react";

import type { Pages } from "../../../api/lists.ts";
import { Row } from "../../../components/index.ts";
import { grouped } from "../../../language/grouped.ts";
import type { Language } from "../../../locales/locale.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import {
  type ExaminationsStrings,
  examinationsStrings,
} from "../../../locales/part-strings.ts";
import { Link } from "../../../navigation/routing.tsx";
import { shownMoment } from "../../../time/shown.ts";

/** An attempt, with the entry that made it. */
export interface AttemptOf<Value extends ResultsOfEntry> {
  readonly entry: Value;
  readonly attempt: ResultOfAttempt;
}

/** The attempts of `entries`, those of each together. */
function attemptsOf<Value extends ResultsOfEntry>(
  entries: readonly Value[],
): readonly AttemptOf<Value>[] {
  return entries.flatMap((entry) =>
    entry.attempts.map((attempt) => ({ entry, attempt })),
  );
}

/** The attempts of the entries of `pages`. */
export function useAttempts<Value extends ResultsOfEntry>(
  pages: Pages<Value>,
): Pages<AttemptOf<Value>> {
  const { rows: entries } = pages;
  const rows = useMemo(
    () => (entries === undefined ? undefined : attemptsOf(entries)),
    [entries],
  );
  return { ...pages, rows };
}

/**
 * The score `shown` among `outcomes`, the total unless another is asked for,
 * with its maximum where one is declared; nothing where the test has none.
 */
export function shownScore(
  outcomes: readonly TestOutcome[],
  language: Language,
  strings: ExaminationsStrings,
  shown = "SCORE",
): string {
  const number = new Intl.NumberFormat(language);
  const outcome = outcomes.find(({ identifier }) => identifier === shown);
  if (outcome === undefined) {
    return "";
  }
  const words = strings.results;
  const { value: held, maximum } = outcome;
  const value = held && numberOf(held);
  if (value === undefined) {
    return words.score(words.noValue);
  }
  return words.score(
    maximum === undefined
      ? number.format(value)
      : words.scoreOf(number.format(value), number.format(maximum)),
  );
}

/**
 * The score reports of an entry, each with its number, its state, and its
 * times (`specs/platform/score-reports` "Reports listed for staff").
 */
function Reports({
  reports,
}: {
  readonly reports: readonly ListedReport[];
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const language = useLanguage();
  return reports.length === 0 ? null : (
    <ul className="staff-list">
      {reports.map(({ number, issued_at: issued, withdrawn_at: withdrawn }) => (
        <li key={number}>
          {withdrawn === undefined
            ? words.reportIssued(grouped(number), shownMoment(issued, language))
            : words.reportWithdrawn(
                grouped(number),
                shownMoment(issued, language),
                shownMoment(withdrawn, language),
              )}
        </li>
      ))}
    </ul>
  );
}

/** The row of an attempt, called `name`, of the examination `examination`. */
export function AttemptRow({
  name,
  note,
  examination,
  rankedBy,
  hasIncident = false,
  row: { entry, attempt },
  actions,
}: {
  readonly name: string;
  /** What tells it from its like, such as the candidate's reference. */
  readonly note: string;
  readonly examination: string;
  /** The score that ranks beside others, shown in place of the total. */
  readonly rankedBy?: string | undefined;
  /** Whether to say that an incident is recorded of the entry. */
  readonly hasIncident?: boolean;
  readonly row: AttemptOf<ResultsOfEntry>;
  readonly actions?: ReactNode;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.results;
  const language = useLanguage();
  const { number, status, outcomes, sections_cut_short: cutShort } = attempt;
  return (
    <Row
      title={
        // An attempt in progress has no result to show.
        status === "in_progress" ? (
          name
        ) : (
          <Link to={`/examinations/${examination}/results/${attempt.attempt}`}>
            {name}
          </Link>
        )
      }
      value={
        status === "final"
          ? shownScore(outcomes, language, areaStrings, rankedBy)
          : words.statuses[status]
      }
      actions={actions}
    >
      <p>
        {[
          note,
          ...(entry.withdrawn
            ? [areaStrings.examinations.entryStates.withdrawn]
            : []),
          ...(entry.attempts.length === 1 ? [] : [words.attemptNumber(number)]),
          ...(cutShort.length === 0 ? [] : [words.isCutShort]),
          ...(hasIncident ? [words.hasIncident] : []),
          ...(attempt.terminated ? [words.isTerminated] : []),
          ...(attempt.not_rescored ? [words.isNotRescored] : []),
          ...(entry.released_at === undefined ? [] : [words.isReleased]),
          ...(entry.rank?.attempt === attempt.attempt
            ? [words.rankOf(entry.rank.rank, entry.rank.ranked)]
            : []),
          ...(entry.rank?.attempt === attempt.attempt && entry.rank.cut
            ? [
                words.cutOf(
                  entry.rank.cut.within,
                  entry.rank.cut.entries_within,
                ),
              ]
            : []),
        ].join(", ")}
      </p>
      {/* A report names no attempt: the entry's first row lists them. */}
      {attempt === entry.attempts[0] ? (
        <Reports reports={entry.reports} />
      ) : null}
    </Row>
  );
}
