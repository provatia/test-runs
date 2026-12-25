/**
 * The result of a completed attempt, for whoever answers a candidate or
 * their parents: what the candidate reads of it, how it came about, and each
 * question with the answer given, the right one, and what it earned.
 */
import type {
  Examination,
  ResultOfOneAttempt,
  Scope,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useActorNames } from "../../../api/actor-names.tsx";
import { useLoaded } from "../../../api/loading.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { ActionLink } from "../../../navigation/routing.tsx";
import { shownMoment } from "../../../time/shown.ts";
import { CutShort } from "./cut-short.tsx";
import { AwaitedScores } from "./engine-outcomes.tsx";
import { History } from "./history.tsx";
import { Questions } from "./questions.tsx";
import { Scores } from "./scores.tsx";
import { standingWithdrawal, WithdrawnNotice } from "./withdrawal.tsx";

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
  // It says what candidates read, and whether it is closed: until then, a
  // candidate is withdrawn on the screen of the candidates.
  const { value: held } = useLoaded<Examination>(
    scopes.includes("examinations:read")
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
  const scores = { result, examination: held, scopes, onChanged: reload };
  return (
    <Page
      title={result.name}
      parent={parent}
      lead={
        <>
          <p>{result.reference}</p>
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
      <AwaitedScores result={result} scopes={scopes} onGiven={reload} />
      <Scores areRead {...scores} />
      <History result={result} scopes={scopes} names={names} />
      <Questions result={result} scopes={scopes} names={names} />
      <Scores areRead={false} {...scores} />
      {held?.state !== "closed" ||
      !scopes.includes("results:release") ||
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
    </Page>
  );
}
