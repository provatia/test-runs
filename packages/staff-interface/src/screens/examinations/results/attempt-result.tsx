/**
 * The result of a completed attempt, for whoever answers a candidate or
 * their parents: what the candidate reads of it, how it came about, and each
 * question with the answer given, the right one, and what it earned.
 */
import type {
  ExaminationInFull,
  ResultOfOneAttempt,
  Scope,
  Test,
} from "@provatia/platform-client";
import { Fragment, type ReactNode } from "react";

import { useActorNames } from "../../../api/actor-names.tsx";
import { useLoaded } from "../../../api/loading.ts";
import { Notice } from "../../../components/index.ts";
import { FileButton } from "../../../forms/file-button.tsx";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { ActionLink, Link } from "../../../navigation/routing.tsx";
import { shownMoment } from "../../../time/shown.ts";
import { localTimeZone } from "@provatia/player-components/time-zone";
import { offeredPath, readsOffered } from "../offered.ts";
import { CutShort } from "./cut-short.tsx";
import { AwaitedScores } from "./engine-outcomes.tsx";
import { History } from "./history.tsx";
import { HeldBack } from "./hold.tsx";
import { Questions } from "./questions.tsx";
import { Scores } from "./scores.tsx";
import { ScoresAtWork } from "./scores-at-work.tsx";
import { standingWithdrawal, WithdrawnNotice } from "./withdrawal.tsx";

/**
 * Whose result `result` is, by which of their attempts, and the way to the
 * others, with the one that decides their rank.
 */
function Whose({
  result: { attempt, attempts, examination, reference },
}: {
  readonly result: ResultOfOneAttempt;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const number = attempts.find((each) => each.attempt === attempt)?.number ?? 1;
  const others = attempts.filter((each) => each.attempt !== attempt);
  return (
    <>
      <p>
        {number === 1 && others.length === 0
          ? reference
          : `${reference}, ${words.attemptNumber(number)}`}
      </p>
      {others.length === 0 ? null : (
        <p>
          {words.otherAttempts}
          {others.map((other, index) => (
            <Fragment key={other.attempt}>
              {index === 0 ? " " : ", "}
              <Link
                to={`/examinations/${examination}/results/${other.attempt}`}
              >
                {words.attemptNumber(other.number)}
              </Link>
              {other.ranked ? ` (${words.isRankedBy})` : null}
            </Fragment>
          ))}
        </p>
      )}
    </>
  );
}

/** Where each verdict on a result is given, below the page of the result. */
const VERDICT_PATHS = {
  hold: "hold",
  reinstatement: "withdrawal",
  "termination-lifting": "termination",
  withdrawal: "withdrawal",
};

/** The screen of the result of the attempt `id` of `examination`. */
export function AttemptResult({
  examination,
  id,
  scopes,
}: {
  readonly examination: string;
  readonly id: string;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.results;
  const language = useLanguage();
  const names = useActorNames();
  const {
    value: result,
    tag,
    refusal,
    reload,
    renew,
  } = useLoaded<ResultOfOneAttempt>(`/v1/attempts/${id}/result`);
  // It says what candidates read, what the test needs of them, and whether it
  // is closed: until then, a candidate is withdrawn on their own screen.
  const reading = useLoaded<ExaminationInFull>(
    scopes.includes("examinations:read")
      ? `/v1/examinations/${examination}`
      : undefined,
    { isAside: true },
  );
  const { value: held } = reading;
  const readsTest = readsOffered(scopes);
  const { value: test, refusal: unread = reading.refusal } = useLoaded<Test>(
    readsTest && held !== undefined && result !== undefined
      ? offeredPath(held.test, result.test_version)
      : undefined,
    { isAside: true },
  );
  const parent = {
    to: `/examinations/${examination}/results`,
    title: result?.examination_title ?? words.title,
  };
  if (result === undefined) {
    return <UnreadPage title={words.title} parent={parent} refusal={refusal} />;
  }
  const read = { tag, renew };
  const scores = {
    result,
    read,
    examination: held,
    test,
    scopes,
    onChanged: reload,
  };
  const back = result.withdrawn ? "reinstatement" : "withdrawal";
  const isMoved = result.withdrawn && standingWithdrawal(result) === undefined;
  const isUnreleased = result.released_at === undefined;
  const verdicts = scopes.includes("results:release")
    ? [
        ...(isUnreleased &&
        result.hold === undefined &&
        !result.withdrawn &&
        result.status !== "cancelled"
          ? (["hold"] as const)
          : []),
        ...(result.terminated ? (["termination-lifting"] as const) : []),
        ...(held?.state !== "closed" || isMoved ? [] : ([back] as const)),
      ]
    : [];
  return (
    <Page
      title={result.name}
      parent={parent}
      lead={
        <>
          <Whose result={result} />
          <p>
            {[
              ...(result.status === "final"
                ? []
                : [`${words.statuses[result.status]}.`]),
              ...(result.terminated ? [words.wasTerminated] : []),
              words.completed(shownMoment(result.completed_at, language)),
              result.status === "cancelled"
                ? words.neverReleased
                : isUnreleased
                  ? words.notReleased
                  : words.releasedAt(shownMoment(result.released_at, language)),
              ...(result.cancellable ? [words.cancellable] : []),
            ].join(" ")}
          </p>
          <CutShort
            result={result}
            test={test}
            isAwaited={readsTest && test === undefined && unread === undefined}
          />
        </>
      }
      actions={
        result.report_number === undefined ? undefined : (
          <FileButton
            label={words.downloadReport}
            path={`/v1/reports/${result.report_number}/document`}
            body={{ language, time_zone: localTimeZone() }}
            name={`${result.report_number}.pdf`}
          />
        )
      }
    >
      <WithdrawnNotice result={result} names={names} />
      {isUnreleased && result.hold !== undefined ? (
        <Notice>
          <HeldBack hold={result.hold} />
        </Notice>
      ) : null}
      <AwaitedScores
        result={result}
        read={read}
        needed={held?.candidate_needs?.scores ?? []}
        scopes={scopes}
        onGiven={reload}
      />
      <ScoresAtWork examination={reading} onChanged={reload} />
      {result.withdrawn ? (
        <section className="staff-section">
          <h2>{words.candidateReads}</h2>
          <p>
            {standingWithdrawal(result) === undefined
              ? words.readsMove
              : words.readsWithdrawal}
          </p>
        </section>
      ) : null}
      <Scores areRead {...scores} />
      <History
        result={result}
        examination={held}
        scopes={scopes}
        names={names}
      />
      <Questions result={result} scopes={scopes} names={names} />
      <Scores areRead={false} {...scores} />
      {verdicts.length === 0 ? null : (
        <div className="staff-actions">
          {verdicts.map((verdict) => (
            <ActionLink
              key={verdict}
              to={`/examinations/${examination}/results/${id}/${VERDICT_PATHS[verdict]}`}
            >
              {areaStrings.withdrawals[verdict].heading(result.name)}
            </ActionLink>
          ))}
        </div>
      )}
    </Page>
  );
}
