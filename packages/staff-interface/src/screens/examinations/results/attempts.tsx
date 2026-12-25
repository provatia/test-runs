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

import type { Pages } from "../../../api/loading.ts";
import { Row } from "../../../components/index.ts";
import { grouped } from "../../../language/grouped.ts";
import { shownMoment } from "../../../language/time.ts";
import {
  type ExaminationsStrings,
  examinationsStrings,
} from "../../../locales/examinations/strings.ts";
import type { Language } from "../../../locales/locale.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { Link } from "../../../navigation/routing.tsx";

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

/** The score among `outcomes`, with its maximum where one is declared. */
export function shownScore(
  outcomes: readonly TestOutcome[],
  language: Language,
  strings: ExaminationsStrings,
): string {
  const number = new Intl.NumberFormat(language);
  const score = outcomes.find(({ identifier }) => identifier === "SCORE");
  const value = score === undefined ? undefined : numberOf(score.value);
  if (score === undefined || value === undefined) {
    return "";
  }
  const words = strings.results;
  return words.score(
    score.maximum === undefined
      ? number.format(value)
      : words.scoreOf(number.format(value), number.format(score.maximum)),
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
            ? words.reportIssued(
                grouped(number, " "),
                shownMoment(issued, language, false),
              )
            : words.reportWithdrawn(
                grouped(number, " "),
                shownMoment(issued, language, false),
                shownMoment(withdrawn, language, false),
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
  row: { entry, attempt },
  actions,
}: {
  readonly name: string;
  /** What tells it from its like, such as the candidate's reference. */
  readonly note: string;
  readonly examination: string;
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
          ? shownScore(outcomes, language, areaStrings)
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
