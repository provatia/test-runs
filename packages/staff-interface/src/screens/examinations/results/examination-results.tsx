/**
 * The results of an examination: how many are final and what holds the
 * others, their release once the examination is closed, before it the
 * questions whose keys are to be checked, each result with its score, and,
 * seldom used, the release of some alone, which holds the others back or
 * releases one held back, the export, and the rescoring with
 * what was corrected, with the progress of the one that runs, how much the last
 * one changed, and the results it left a score of.
 */
import {
  type ExaminationInFull,
  type ReleaseCounts,
  type ResultsOfEntry,
  type Scope,
  type Test,
} from "@provatia/platform-client";
import { type ReactNode, useCallback, useMemo, useState } from "react";

import { usePages } from "../../../api/lists.ts";
import { type Loaded, useLoaded } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Button, Notice, Popover } from "../../../components/index.ts";
import { FileButton } from "../../../forms/file-button.tsx";
import { ChoiceBox, useChoices, useChosen } from "../../../lists/choices.tsx";
import { Listing } from "../../../lists/listing.tsx";
import { SearchField } from "../../../lists/search-field.tsx";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import {
  examinationsStrings,
  listEntryStrings,
} from "../../../locales/part-strings.ts";
import { useKept } from "../../../navigation/kept.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { ActionLink, Link } from "../../../navigation/routing.tsx";
import { fileMoment } from "../../../time/shown.ts";
import { offeredPath, readsOffered } from "../offered.ts";
import { namedOutcomes } from "../outcomes.ts";
import { StandardisedNote } from "../standardised-note.tsx";
import { type AttemptOf, AttemptRow, useAttempts } from "./attempts.tsx";
import { countDoubted, KeysToCheck } from "./keys-to-check.tsx";
import { Release } from "./release.tsx";
import { ReportsDownload } from "./reports-download.tsx";
import {
  CohortScoresAwaited,
  useScoresAtWork,
  useWorkOnScores,
} from "./scores-at-work.tsx";
import { resultsWorkbook, takesAnswers } from "./workbook.ts";

/**
 * What is at work on the results of `examination`, on its scores or the count
 * of its right answers, with `onChanged` called as it begins and as it ends.
 * Once the scores stand, it says how much the last rescoring changed, which
 * leads to the changes.
 */
function Progress({
  examination,
  onChanged,
}: {
  readonly examination: Loaded<ExaminationInFull>;
  readonly onChanged: () => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const { value } = examination;
  const last = value?.last_rescoring;
  const isCounting = value?.counting_right_answers === true;
  const said = useScoresAtWork(value);
  useWorkOnScores(
    said === undefined ? (isCounting ? "answers" : undefined) : "scores",
    examination,
    onChanged,
  );
  return (
    <p role="status">
      {said ?? (
        <>
          {value !== undefined && last !== undefined ? (
            <>
              {words.lastRescoring}{" "}
              <Link to={`/examinations/${value.id}/results/rescoring/changes`}>
                {words.changed.counts(
                  last.scores_changed,
                  value.rank === undefined ? undefined : last.ranks_changed,
                )}
              </Link>
              {isCounting ? <br /> : null}
            </>
          ) : null}
          {isCounting ? words.keysToCheck.counting : null}
        </>
      )}
    </p>
  );
}

/**
 * What the examination was rescored with: the versions of questions in the
 * place of those of the test, and the scoring of a later version of it.
 */
function Replacements({
  examination,
  scopes,
}: {
  readonly examination: ExaminationInFull;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().results;
  const { test, scored_test_version: scoredBy, replacements } = examination;
  const inPlace = [
    ...(scoredBy === undefined
      ? []
      : [{ id: test, title: words.rescoredScoring, version: scoredBy }]),
    ...replacements.map(({ item, title, version }) => ({
      id: item,
      title,
      version,
    })),
  ];
  return inPlace.length === 0 ? null : (
    <section className="staff-section">
      <h2>{words.replacements}</h2>
      <ul className="staff-list">
        {inPlace.map(({ id, title, version }) => {
          const named = `${title}, ${strings.content.versionNumber(version)}`;
          return (
            <li key={id}>
              {scopes.includes("content:read") ? (
                <Link to={`/item-bank/${id}/versions/${String(version)}`}>
                  {named}
                </Link>
              ) : (
                named
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}

/**
 * The results of the examination `id`, for a staff member whose scopes are
 * `scopes`.
 */
export function ExaminationResults({
  id,
  scopes,
}: {
  readonly id: string;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const strings = useStrings();
  const areaStrings = examinationsStrings.useStrings();
  const { examinations: shared, results: words } = areaStrings;
  const list = listEntryStrings.useStrings();
  const language = useLanguage();
  const path = `/v1/examinations/${id}`;
  const examination = useLoaded<ExaminationInFull>(path);
  const counts = useLoaded<ReleaseCounts>(`${path}/release`);
  // It says what the scores are called in a download.
  const {
    test,
    test_version: offered,
    scored_test_version: scoredBy,
  } = examination.value ?? {};
  const read = useLoaded<Test>(
    readsOffered(scopes) && test !== undefined && offered !== undefined
      ? offeredPath(test, scoredBy ?? offered)
      : undefined,
    { isAside: true },
  );
  const [sought, setSought] = useKept("sought", "");
  const [isNarrowed, setIsNarrowed] = useKept("narrowed", false);
  const notRescored = counts.value?.not_rescored ?? 0;
  // A later rescoring may have left none.
  const showsNotRescored = isNarrowed && notRescored > 0;
  const filter = new URLSearchParams({
    ...(sought === "" ? {} : { starts_with: sought }),
    ...(showsNotRescored ? { not_rescored: "true" } : {}),
  }).toString();
  const results = usePages<ResultsOfEntry>(
    `${path}/results${filter === "" ? "" : `?${filter}`}`,
  );
  const pages = useAttempts(results);
  const releasing = useOperation();
  const [isChoosing, setIsChoosing] = useState(false);
  const [lacksAnswers, setLacksAnswers] = useState(false);
  const choices = useChoices<string>();
  const chosen = new Set(useChosen(choices));
  // What a release takes is what was counted, and no result that became
  // final since.
  const final = useMemo(
    () => counts.value?.releasable_entries ?? [],
    [counts.value],
  );
  const heldBack = useMemo(
    () => new Set(counts.value?.held_entries),
    [counts.value],
  );
  const choosable = useMemo(
    () => new Set([...final, ...heldBack]),
    [final, heldBack],
  );
  const withIncidents = useMemo(
    () => new Set(counts.value?.releasable_with_incidents),
    [counts.value],
  );
  const rankedBy = examination.value?.rank?.outcomes[0];
  const { reload: reloadResults } = results;
  const { reload: reloadCounts } = counts;
  const reload = useCallback(() => {
    reloadResults();
    reloadCounts();
  }, [reloadResults, reloadCounts]);
  const row = useCallback(
    (shown: AttemptOf<ResultsOfEntry>) => {
      const { entry, attempt } = shown;
      return (
        <AttemptRow
          name={entry.name}
          note={entry.reference}
          examination={id}
          rankedBy={rankedBy}
          hasIncident={withIncidents.has(entry.entry)}
          row={shown}
          actions={
            isChoosing &&
            choosable.has(entry.entry) &&
            attempt === entry.attempts[0] ? (
              <ChoiceBox<string>
                choices={choices}
                rowKey={entry.entry}
                value={entry.entry}
                label={words.choose(entry.name)}
              />
            ) : undefined
          }
        />
      );
    },
    [id, words, rankedBy, isChoosing, choices, choosable, withIncidents],
  );
  const parent = {
    to: `/examinations/${id}`,
    title: examination.value?.title ?? strings.areas.examinations,
  };
  if (examination.value === undefined || counts.value === undefined) {
    return (
      <UnreadPage
        title={words.title}
        parent={parent}
        refusal={examination.refusal ?? counts.refusal}
      />
    );
  }
  const {
    state,
    title,
    results_released: releasedBy,
    candidates_may_cancel: mayCancel,
    cohort_scores: cohortScores,
  } = examination.value;
  const counted = counts.value;
  const outcomes =
    read.value === undefined ? [] : namedOutcomes(read.value, strings.scores);
  const {
    not_final: notFinal,
    held,
    released,
    results: resultCount,
    keys_to_check: keysToCheck,
    corrected_content: corrected,
  } = counted;
  const readsContent = scopes.includes("content:read");
  // Whoever reads no content is not told of each before the close.
  const inDoubt = readsContent
    ? countDoubted(keysToCheck)
    : (examination.value.keys_in_doubt ?? 0);
  const releases = scopes.includes("results:release") && state === "closed";
  const toRelease = isChoosing
    ? [...choosable].filter((entry) => chosen.has(entry))
    : final;
  const toHold = isChoosing ? final.filter((entry) => !chosen.has(entry)) : [];
  const rescores = scopes.includes("results:write") && state !== "draft";
  return (
    <Page
      title={words.title}
      parent={parent}
      lead={
        <p>
          {[
            ...(final.length === 0
              ? []
              : [
                  mayCancel && state === "published"
                    ? words.finalCount(final.length)
                    : words.readyCount(final.length),
                ]),
            ...(notFinal === 0 ? [] : [words.notFinalCount(notFinal)]),
            ...(held === 0 ? [] : [words.heldCount(held)]),
            ...(released === 0 ? [] : [words.releasedCount(released)]),
            ...(state === "published" && releasedBy === "by_staff"
              ? [words.releasedOnceClosed]
              : []),
          ].join(" ")}
        </p>
      }
      actions={
        <>
          <Popover look="text" label={strings.more}>
            {releases && (final.length > 1 || heldBack.size > 0) ? (
              <Button
                variant="text"
                onPress={() => {
                  // Whoever holds back one of 5,000 unticks that one.
                  choices.reset(final.map((entry) => [entry, entry]));
                  setIsChoosing(!isChoosing);
                }}
              >
                {isChoosing ? words.stopChoosing : words.releaseSome}
              </Button>
            ) : null}
            <FileButton
              label={words.export}
              variant="text"
              path={`${path}/results/export?labels=true&without_attempt=true`}
              beside={`${path}/results/answers`}
              made={(exported, answered, asked) => {
                setLacksAnswers(!takesAnswers(answered));
                return resultsWorkbook(
                  exported,
                  answered,
                  { state, outcomes, counts: counted, asked },
                  {
                    examinations: areaStrings,
                    list,
                    scores: strings.scores,
                  },
                  language,
                );
              }}
              name={(asked) =>
                `${words.exportFile} ${title} ${fileMoment(asked)}.xlsx`
              }
            />
            <p className="provatia-field-description">{words.exportPurpose}</p>
            <StandardisedNote scores={cohortScores} />
            {examination.value.score_reports ? (
              <ReportsDownload examination={examination.value} />
            ) : null}
            {rescores ? (
              <ActionLink
                to={`/examinations/${id}/results/rescoring`}
                variant="text"
              >
                {words.rescore}
              </ActionLink>
            ) : null}
            <Button variant="text" onPress={reload}>
              {shared.refresh}
            </Button>
          </Popover>
          {releases ? (
            <Release
              id={id}
              title={title}
              entries={toRelease}
              toHold={toHold}
              held={heldBack}
              others={
                final.length +
                notFinal +
                held -
                toRelease.length -
                toHold.length
              }
              toRank={
                examination.value.rank?.shown_to_candidates === true
                  ? (counted.to_rank ?? 0)
                  : 0
              }
              withIncidents={
                toRelease.filter((entry) => withIncidents.has(entry)).length
              }
              corrected={corrected}
              isCounting={examination.value.counting_right_answers === true}
              inDoubt={inDoubt}
              rescores={rescores}
              releasing={releasing}
              onAnswered={(isWhole) => {
                // Without the choice, the next press would release those held
                // back too.
                if (isWhole) {
                  setIsChoosing(false);
                }
                reload();
              }}
            />
          ) : null}
        </>
      }
    >
      <RefusalNotice
        refusal={releasing.refusal}
        rules={{
          result_not_final: words.notFinal,
          result_held: words.heldMeanwhile,
          results_released: words.heldMeanwhile,
          "/reason": areaStrings.withdrawals.rules["/reason"],
        }}
      />
      {lacksAnswers ? (
        <div className="staff-section">
          <Notice>{words.withoutAnswers}</Notice>
          <FileButton
            label={words.downloadAnswers}
            path={`${path}/results/answers`}
            name={`${words.questions.answersSheet} ${title}.csv`}
          />
        </div>
      ) : null}
      <Progress examination={examination} onChanged={reload} />
      <CohortScoresAwaited examination={examination.value} />
      {notRescored === 0 ? null : (
        <div className="staff-section">
          <Notice>{words.notRescoredCount(notRescored)}</Notice>
          <Button onPress={() => setIsNarrowed(!isNarrowed)}>
            {isNarrowed ? words.showEveryResult : words.showNotRescored}
          </Button>
        </div>
      )}
      <KeysToCheck
        examination={examination.value}
        counts={counted}
        inDoubt={inDoubt}
        readsContent={readsContent}
        confirms={rescores}
        onConfirmed={reloadCounts}
      />
      <div className="staff-section">
        {keysToCheck.length === 0 ? null : <h2>{words.count(resultCount)}</h2>}
        {isChoosing ? (
          <>
            <p>
              {[
                ...(final.length === 0 ? [] : [words.chooseWhom]),
                ...(heldBack.size === 0 ? [] : [words.chooseHeld]),
              ].join(" ")}
            </p>
            <div className="staff-actions">
              <Button
                onPress={() => {
                  choices.reset(
                    chosen.size > 0
                      ? []
                      : [...choosable].map((entry) => [entry, entry]),
                  );
                }}
              >
                {chosen.size > 0 ? words.chooseNobody : words.chooseEveryone}
              </Button>
            </div>
          </>
        ) : null}
        {final.length + notFinal + held + released < 10 ? null : (
          <SearchField
            label={shared.findPerson}
            sought={sought}
            onSearch={setSought}
          />
        )}
        <Listing
          label={words.title}
          pages={pages}
          rowKey={({ attempt }) => attempt.attempt}
          emptyText={sought === "" ? words.noResults : shared.nobodyFound}
        >
          {row}
        </Listing>
      </div>
      <Replacements examination={examination.value} scopes={scopes} />
    </Page>
  );
}
