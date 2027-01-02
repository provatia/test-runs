/**
 * An attempt of an entry as a row, as the results of an examination and
 * those of a candidate show it: its score, or why it has none, and what a
 * reader of the score is to know of the attempt and of its entry.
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
import { HeldBack } from "./hold.tsx";
import { inItsRange } from "./values.tsx";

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
 * by the name candidates read it by, if they do, with its maximum where one is
 * declared; nothing where the test has none.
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
  const value = outcome.value && numberOf(outcome.value);
  if (value === undefined) {
    return words.score(words.noValue, outcome.label);
  }
  return words.score(
    inItsRange(number.format(value), outcome, language, words),
    outcome.label,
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
  const rank = entry.rank?.attempt === attempt.attempt ? entry.rank : undefined;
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
          ...(rank === undefined
            ? []
            : [
                (rank.final ? words.rankOf : words.rankSoFar)(
                  rank.rank,
                  rank.ranked,
                ),
              ]),
          ...(rank?.cut === undefined
            ? []
            : [
                words.cutOf(rank.cut.within, rank.cut.entries_within),
                ...(rank.cut.eligible ? [] : [words.notForCut]),
              ]),
          ...(rank?.changed_at === undefined
            ? []
            : [
                words.rankChanged(
                  shownMoment(rank.changed_at, language),
                  rank.cut !== undefined,
                ),
              ]),
        ].join(", ")}
      </p>
      {/* Neither names an attempt: the entry's first row shows them. */}
      {attempt === entry.attempts[0] ? (
        <>
          {entry.hold === undefined ||
          entry.released_at !== undefined ? null : (
            <HeldBack hold={entry.hold} />
          )}
          <Reports reports={entry.reports} />
        </>
      ) : null}
    </Row>
  );
}
