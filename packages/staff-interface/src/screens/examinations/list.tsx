/**
 * The examinations, by when they need someone: now, next, and those that
 * are done; each with what it awaits and the one thing to do with it.
 */
import type { ListedExamination, Scope, Test } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useEvery, usePages } from "../../api/lists.ts";
import { useLoaded } from "../../api/loading.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import { Highlight, Row, Rows } from "../../components/index.ts";
import { useKeys } from "../../keys.ts";
import { Listing } from "../../lists/listing.tsx";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import { examinationsStrings } from "../../locales/part-strings.ts";
import { Page } from "../../navigation/page.tsx";
import { ActionLink, Link, useNavigate } from "../../navigation/routing.tsx";
import {
  FOLLOWED_AFTER_MILLISECONDS,
  needsKeysChecked,
  needsNobody,
  shownOpening,
  shownOpenTimes,
  shownResults,
  type Stage,
  stageOf,
} from "./stage.ts";

/** Each part of the list follows what others do, such as who waits. */
const FOLLOWED = { followedAfter: FOLLOWED_AFTER_MILLISECONDS } as const;

/** The path of the screen that creates an examination. */
const NEW = "/examinations/new";

/** What is to be known first of `examination`, which is at `stage`. */
function Standing({
  examination,
  stage,
}: {
  readonly examination: ListedExamination;
  readonly stage: Stage;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.examinations;
  const language = useLanguage();
  const {
    closes_at: closes,
    entries_waiting: waiting,
    responses_to_mark: toMark = 0,
    keys_in_doubt: doubted = 0,
    cohort_scores_refused: refused,
  } = examination;
  const when = shownOpenTimes(examination, areaStrings, language);
  switch (stage) {
    case "draft":
      return `${words.isDraft} ${when}`;
    case "published":
      return when;
    case "running":
      return (
        <>
          {waiting === 0 ? null : (
            <>
              <Highlight>{words.waiting(waiting)}</Highlight>{" "}
            </>
          )}
          {doubted === 0 ? null : (
            <>
              <Highlight>{words.keysInDoubt(doubted)}</Highlight>{" "}
            </>
          )}
          {shownOpening(closes, areaStrings, language)}
        </>
      );
    case "marking":
      return words.toMark(toMark);
    case "scoring":
      return refused === undefined
        ? when
        : words.cohortRefused(areaStrings.results.cohort.refusals[refused]);
    case "checking":
      return <Highlight>{words.keysInDoubt(doubted)}</Highlight>;
    case "releasing":
    case "awaiting":
      return shownResults(examination, areaStrings);
    case "done":
      return when;
  }
}

/**
 * Whether candidates of `examination` wait for a staff member whose scopes
 * are `scopes`: to be let in, or for cohort scores that were refused.
 */
function isAwaiting(
  examination: ListedExamination,
  scopes: readonly Scope[],
): boolean {
  const stage = stageOf(examination);
  return (
    (stage === "scoring" && scopes.includes("results:write")) ||
    (stage === "running" &&
      examination.entries_waiting > 0 &&
      scopes.includes("invigilation:read"))
  );
}

/** The way to what `examination` needs at `stage`, or may be looked at for. */
function StageLink({
  examination,
  stage,
  isJob,
  scopes,
}: {
  readonly examination: ListedExamination;
  readonly stage: Stage;
  /** Whether it is the first thing to do of the screen. */
  readonly isJob: boolean;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const { id, title } = examination;
  const path = `/examinations/${id}`;
  const enters = scopes.includes("entries:write");
  const link = (
    to: string,
    text: string,
    variant: "primary" | "secondary" | "text" = "secondary",
  ) => (
    <ActionLink
      to={`${path}${to}`}
      label={words.ofExamination(text, title)}
      variant={variant}
    >
      {text}
    </ActionLink>
  );
  switch (stage) {
    case "draft":
      return scopes.includes("examinations:write")
        ? link("", words.finish)
        : null;
    case "published":
      return enters ? link("/access-codes", words.shareCodes) : null;
    case "running":
      if (enters && !examination.codes_used) {
        return link("/access-codes", words.shareCodes);
      }
      if (needsKeysChecked(examination)) {
        return link("/results", words.checkKeys);
      }
      return needsNobody(examination)
        ? scopes.includes("results:read")
          ? link("/results", words.results, "text")
          : null
        : scopes.includes("invigilation:read")
          ? link(
              "/invigilation",
              words.openInvigilation,
              isJob ? "primary" : "secondary",
            )
          : null;
    case "marking":
      return link("/marking", words.mark);
    case "scoring":
      return link(
        "/cohort-scores",
        words.cohortScores,
        isJob ? "primary" : "secondary",
      );
    case "releasing":
      return link("/results", words.release);
    case "checking":
      return link("/results", words.checkKeys);
    case "awaiting":
    case "done":
      return scopes.includes("results:read")
        ? link("/results", words.results, "text")
        : null;
  }
}

/** What an organisation without an examination needs first. */
function FirstStep({
  scopes,
}: {
  readonly scopes: readonly Scope[];
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const tests = useLoaded<{ readonly data: readonly Test[] }>(
    "/v1/tests?limit=1",
  );
  const records = useLoaded<{ readonly data: readonly unknown[] }>(
    "/v1/candidate-records?limit=1",
  );
  if (tests.value === undefined || records.value === undefined) {
    return <RefusalNotice refusal={tests.refusal ?? records.refusal} />;
  }
  const lacksTest = tests.value.data.length === 0;
  const [said, to, text] = lacksTest
    ? scopes.includes("content:write")
      ? [words.noTest, "/item-bank/new-test", words.makeTest]
      : [words.noTestYet]
    : records.value.data.length === 0
      ? [words.noCandidate, "/candidates", words.addCandidates]
      : [words.none, NEW, words.create];
  return (
    <div className="staff-empty">
      <p>{said}</p>
      {to === undefined ? null : (
        <div className="staff-actions">
          <ActionLink to={to} variant="primary">
            {text}
          </ActionLink>
          {lacksTest ? (
            <ActionLink to="/item-bank/import">{words.importTest}</ActionLink>
          ) : null}
        </div>
      )}
    </div>
  );
}

export function Examinations({
  scopes,
}: {
  readonly scopes: readonly Scope[];
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const drafts = useEvery<ListedExamination>(
    "/v1/examinations?state=draft",
    FOLLOWED,
  );
  const published = useEvery<ListedExamination>(
    "/v1/examinations?state=published",
    FOLLOWED,
  );
  const awaiting = useEvery<ListedExamination>(
    "/v1/examinations?state=closed&awaiting=true",
    FOLLOWED,
  );
  const done = usePages<ListedExamination>(
    "/v1/examinations?state=closed&awaiting=false&order=newest&limit=10",
    FOLLOWED,
  );
  const isWriter = scopes.includes("examinations:write");
  const navigate = useNavigate();
  const areKeysOn = useKeys((key) => {
    const isNew = isWriter && key.toLowerCase() === "n";
    if (isNew) {
      navigate(NEW);
    }
    return isNew;
  });

  const byOpening = (one: ListedExamination, other: ListedExamination) =>
    Date.parse(one.opens_at) - Date.parse(other.opens_at);
  const lists = [drafts, published, awaiting];
  const isRead = lists.every((list) => list.isRead);
  const refusal = lists.find((list) => list.refusal !== undefined)?.refusal;
  // One that is published or closed between two readings is in two lists,
  // and has gone on to the later.
  const open = new Map(
    lists.flatMap(({ entries }) => entries).map((each) => [each.id, each]),
  );
  for (const { id } of done.rows ?? []) {
    open.delete(id);
  }
  const at = (...stages: readonly Stage[]) =>
    [...open.values()]
      .filter((examination) => stages.includes(stageOf(examination)))
      .toSorted(byOpening);
  const isLeftAlone = (examination: ListedExamination) =>
    needsNobody(examination) && !needsKeysChecked(examination);
  const now = [
    ...at("running").filter((each) => !isLeftAlone(each)),
    ...at("scoring"),
    ...at("marking", "releasing", "checking", "awaiting", "done"),
    ...at("running").filter(isLeftAlone),
  ];
  // One button of the screen is filled: that of the first who wait.
  const job = now.find((examination) => isAwaiting(examination, scopes))?.id;
  const next = at("draft", "published");
  const isEmpty =
    isRead && now.length + next.length === 0 && done.rows?.length === 0;
  const row = (examination: ListedExamination) => {
    const stage = stageOf(examination);
    return (
      <Row
        title={
          <Link to={`/examinations/${examination.id}`}>
            {examination.title}
          </Link>
        }
        actions={
          <StageLink
            examination={examination}
            stage={stage}
            isJob={examination.id === job}
            scopes={scopes}
          />
        }
      >
        {/* Who waits, and the next stage, come while the list is shown. */}
        <span role="status">
          <Standing examination={examination} stage={stage} />
        </span>
      </Row>
    );
  };

  return (
    <Page
      title={strings.areas.examinations}
      actions={
        isWriter && !isEmpty ? (
          <ActionLink
            to={NEW}
            variant={job === undefined ? "primary" : "secondary"}
            {...(areKeysOn ? { shortcut: "N" } : {})}
          >
            {words.create}
          </ActionLink>
        ) : undefined
      }
    >
      <RefusalNotice refusal={refusal} />
      {isEmpty ? (
        isWriter ? (
          <FirstStep scopes={scopes} />
        ) : (
          <p>{words.none}</p>
        )
      ) : !isRead && refusal === undefined ? null : (
        <>
          {now.length === 0 && !isRead ? null : (
            <section className="staff-section">
              <h2>{words.now}</h2>
              {now.length === 0 ? (
                <p>{words.nothingNow}</p>
              ) : (
                <Rows label={words.now} rows={now} rowKey={({ id }) => id}>
                  {row}
                </Rows>
              )}
            </section>
          )}
          {next.length === 0 ? null : (
            <section className="staff-section">
              <h2>{words.next}</h2>
              <Rows label={words.next} rows={next} rowKey={({ id }) => id}>
                {row}
              </Rows>
            </section>
          )}
          {(done.rows?.length === 0 && !done.hasOthers) ||
          (done.rows === undefined && refusal !== undefined) ? null : (
            <section className="staff-section">
              <h2>{words.done}</h2>
              <Listing
                label={words.done}
                pages={done}
                rowKey={({ id }) => id}
                emptyText=""
                isRefusalSaid={refusal !== undefined}
              >
                {row}
              </Listing>
            </section>
          )}
        </>
      )}
    </Page>
  );
}
