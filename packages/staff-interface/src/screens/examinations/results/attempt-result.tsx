/**
 * The result of a completed attempt, for whoever answers a candidate or
 * their parents: the score, and each question as it was asked, with the
 * answer given and what it earned. What traces a score that is in doubt
 * waits beneath each.
 */
import type {
  AnsweredItem,
  Examination,
  ItemOfResult,
  ResultOfOneAttempt,
  Scope,
  TestOutcome,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useActorNames } from "../../../api/actor-names.tsx";
import { useLoaded } from "../../../api/loading.ts";
import { ReadInPlace } from "../../../api/reads.tsx";
import { FileButton } from "../../../forms/file-button.tsx";
import { filesOf, ItemShown } from "../../../item/item-shown.tsx";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { ActionLink, Link } from "../../../navigation/routing.tsx";
import { shownMoment } from "../../../time/shown.ts";
import { MINUTE_SECONDS } from "../../../time/units.ts";
import { questionName } from "../question.ts";
import { UnscannedFiles } from "../unscanned-files.tsx";
import { shownScore } from "./attempts.tsx";
import { CutShort } from "./cut-short.tsx";
import { EngineOutcomes } from "./engine-outcomes.tsx";
import { History } from "./history.tsx";
import { Marks } from "./marks.tsx";
import { useNear } from "./near.ts";
import { ValueList } from "./values.tsx";
import { standingWithdrawal, WithdrawnNotice } from "./withdrawal.tsx";

/** `seconds` as minutes and seconds in `language`. */
function shownDuration(seconds: number, language: string): string {
  const whole = Math.round(seconds);
  const part = (value: number, unit: "minute" | "second") =>
    new Intl.NumberFormat(language, { style: "unit", unit }).format(value);
  return [
    ...(whole < MINUTE_SECONDS
      ? []
      : [part(Math.floor(whole / MINUTE_SECONDS), "minute")]),
    part(whole % MINUTE_SECONDS, "second"),
  ].join(" ");
}

/** The outcomes of `item` as the result holds them, without their maxima. */
function outcomesOf(item: ItemOfResult): readonly TestOutcome[] {
  return Object.entries(item.outcomes).map(([identifier, value]) => ({
    identifier,
    value,
  }));
}

/** What the score of `item` is traced by: its variables and its version. */
function Trace({
  attempt,
  item,
  readsContent,
}: {
  readonly attempt: string;
  readonly item: ItemOfResult;
  readonly readsContent: boolean;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().results;
  const language = useLanguage();
  const { key, item: id, version, outcomes, responses, duration } = item;
  return (
    <details className="staff-details">
      <summary>{words.trace}</summary>
      <dl className="staff-facts">
        <dt>{words.key}</dt>
        <dd>
          <code>{key}</code>
        </dd>
        {responses === undefined ? null : (
          <>
            <dt>{words.responses}</dt>
            <dd>
              <ValueList attempt={attempt} values={responses} />
            </dd>
          </>
        )}
        <dt>{words.outcomes}</dt>
        <dd>
          <ValueList attempt={attempt} values={outcomes} />
        </dd>
        <dt>{words.duration}</dt>
        <dd>{shownDuration(duration, language)}</dd>
        {readsContent ? (
          <>
            <dt>{words.item}</dt>
            <dd>
              <Link to={`/item-bank/${id}/versions/${String(version)}`}>
                {strings.content.versionNumber(version)}
              </Link>
            </dd>
          </>
        ) : null}
      </dl>
    </details>
  );
}

/** The question `item` of the result of the attempt `attempt`. */
function Question({
  examination,
  attempt,
  item,
  scopes,
  names,
}: {
  readonly examination: string;
  readonly attempt: string;
  readonly item: ItemOfResult;
  readonly scopes: readonly Scope[];
  readonly names: ReadonlyMap<string, string>;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.results;
  const language = useLanguage();
  const [place, isNear] = useNear<HTMLElement>();
  const readsContent = scopes.includes("content:read");
  // One request for each question looked at, and none for the others.
  const {
    value: answered,
    refusal,
    retry,
  } = useLoaded<AnsweredItem>(
    readsContent && isNear
      ? `/v1/attempts/${attempt}/result/items/${encodeURIComponent(item.key)}`
      : undefined,
    // It is said where the question would stand.
    { isAside: true },
  );
  const { comment, marks, not_rescored: notRescored } = item;
  const name = questionName({ ...answered, ...item }, areaStrings) || item.key;
  const score = shownScore(
    answered?.outcomes ?? outcomesOf(item),
    language,
    areaStrings,
  );
  return (
    <section ref={place} className="staff-section">
      <div className="staff-question">
        <h3>{name}</h3>
        <p>
          {marks !== undefined && marks.state !== "settled"
            ? words.statuses.awaiting_marking
            : score}
        </p>
      </div>
      {notRescored === undefined ? null : (
        <>
          <p>{words.notRescored[notRescored.reason](notRescored.version)}</p>
          {scopes.includes("results:write") ? (
            <>
              <p>{words.notRescoredRemedies[notRescored.reason]}</p>
              <div className="staff-actions">
                <ActionLink
                  to={`/examinations/${examination}/results/rescoring?item=${item.item}`}
                >
                  {words.rescoreAgain(name)}
                </ActionLink>
              </div>
            </>
          ) : null}
        </>
      )}
      {answered === undefined ? (
        <ReadInPlace
          isAwaited={readsContent && isNear && refusal === undefined}
          refusal={refusal}
          onRetry={retry}
        />
      ) : (
        <>
          <ItemShown
            answered={answered}
            files={`/v1/attempts/${attempt}/files`}
          />
          {filesOf(answered.responses).length === 0 ? null : <UnscannedFiles />}
          {filesOf(answered.responses).map(({ id, name: file = id }) => (
            <FileButton
              key={id}
              label={words.saveFile(file)}
              path={`/v1/attempts/${attempt}/files/${id}`}
              name={file}
            />
          ))}
        </>
      )}
      {comment === undefined ? null : (
        <dl className="staff-facts">
          <dt>{words.comment}</dt>
          <dd className="staff-written">{comment}</dd>
        </dl>
      )}
      {marks === undefined ? null : (
        <>
          <Marks question={name} given={marks} names={names} heading="h4" />
          {scopes.includes("results:write") && marks.state === "settled" ? (
            <div className="staff-actions">
              <ActionLink
                to={`/examinations/${examination}/results/${attempt}/${marks.response}`}
              >
                {words.correctionOf(name)}
              </ActionLink>
            </div>
          ) : null}
        </>
      )}
      <Trace attempt={attempt} item={item} readsContent={readsContent} />
    </section>
  );
}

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
    refusal,
    reload,
  } = useLoaded<ResultOfOneAttempt>(`/v1/attempts/${id}/result`);
  // Until the close, a candidate is withdrawn on the screen of the candidates.
  const { value: held } = useLoaded<Examination>(
    scopes.includes("results:release")
      ? `/v1/examinations/${examination}`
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
  const score = shownScore(result.outcomes, language, areaStrings);
  const others = result.outcomes.filter(
    ({ identifier }) => identifier !== "SCORE",
  );
  return (
    <Page
      title={result.name}
      parent={parent}
      lead={
        <>
          <p>{result.reference}</p>
          {score === "" ? null : <p className="staff-said">{score}</p>}
          <p>
            {[
              ...(result.status === "final"
                ? []
                : [`${words.statuses[result.status]}.`]),
              words.completed(shownMoment(result.completed_at, language)),
              result.released_at === undefined
                ? words.notReleased
                : words.releasedAt(shownMoment(result.released_at, language)),
            ].join(" ")}
          </p>
          <CutShort result={result} scopes={scopes} />
        </>
      }
    >
      <WithdrawnNotice result={result} names={names} />
      <EngineOutcomes
        attempt={id}
        result={result}
        scopes={scopes}
        onGiven={reload}
      />
      <History result={result} scopes={scopes} names={names} />
      {held?.state !== "closed" ||
      (result.withdrawn && standingWithdrawal(result) === undefined) ? null : (
        <div className="staff-actions">
          <ActionLink
            to={`/examinations/${examination}/results/${id}/withdrawal`}
          >
            {areaStrings.withdrawals[
              result.withdrawn ? "reinstatement" : "withdrawal"
            ].heading(result.name)}
          </ActionLink>
        </div>
      )}
      <section className="staff-section staff-questions">
        <h2>{words.items}</h2>
        {result.items.length === 0 ? (
          <p>{words.noItems}</p>
        ) : result.items.some(
            ({ number }, index) => number !== undefined && number > index + 1,
          ) ? (
          <p>{words.notOpened}</p>
        ) : null}
        {result.items.map((item) => (
          <Question
            key={item.key}
            examination={examination}
            attempt={id}
            item={item}
            scopes={scopes}
            names={names}
          />
        ))}
      </section>
      {others.length === 0 ? null : (
        <section className="staff-section">
          <h2>{words.outcomes}</h2>
          <ValueList
            attempt={id}
            values={Object.fromEntries(
              others.map(({ identifier, value }) => [identifier, value]),
            )}
          />
        </section>
      )}
    </Page>
  );
}
