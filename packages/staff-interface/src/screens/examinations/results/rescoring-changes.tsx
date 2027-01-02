/**
 * What the last rescoring of an examination changed: how many scores and
 * ranks, what it was rescored with and by whom, whether candidates see their
 * new scores, and each result before and after, which can be saved as a
 * workbook.
 */
import { numberOf } from "@provatia/kernel-client";
import type {
  ExaminationInFull,
  RescoredWith,
  RescoringChange,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { actorName, useActorNames } from "../../../api/actor-names.tsx";
import { readEvery, usePages } from "../../../api/lists.ts";
import { useLoaded } from "../../../api/loading.ts";
import { type Refusal, RefusalNotice } from "../../../api/refusal.tsx";
import { Button, Row } from "../../../components/index.ts";
import { saveFile } from "../../../forms/file-button.tsx";
import { Listing } from "../../../lists/listing.tsx";
import type { Language, Strings } from "../../../locales/locale.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import {
  type ExaminationsStrings,
  examinationsStrings,
  type ListEntryStrings,
  listEntryStrings,
} from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { Link } from "../../../navigation/routing.tsx";
import {
  type CellValue,
  writeWorkbook,
} from "../../../spreadsheets/workbook.ts";
import { shownMoment } from "../../../time/shown.ts";
import { ofWholeTest } from "../outcomes.ts";
import {
  awaitsCohortScores,
  CohortScoresAwaited,
  useScoresAtWork,
  useWorkOnScores,
} from "./scores-at-work.tsx";
import { shownValue } from "./values.tsx";

/** A score before and after. */
type Score = RescoringChange["scores"][number];

/** Whether a score is that of the whole test. */
function isTotal({ identifier }: Score): boolean {
  return identifier === "SCORE";
}

/** What a score is called. */
function nameOf(
  { label, identifier }: Score,
  words: Strings["scores"],
): string {
  return label ?? ofWholeTest(identifier, words) ?? identifier;
}

/**
 * Which sentence says who may have read a score of `examination`: whoever has
 * a released result, before a release whoever read it to keep or cancel it,
 * or nobody. None where candidates read nothing.
 */
function readersOf({
  candidates_read: read,
  first_released_at: releasedAt,
  candidates_may_cancel: mayCancel,
}: ExaminationInFull): "seen" | "readToChoose" | "unseen" | undefined {
  if (read === "nothing") {
    return undefined;
  }
  if (releasedAt !== undefined) {
    return "seen";
  }
  return mayCancel ? "readToChoose" : "unseen";
}

/**
 * The workbook of `changes`: a row for each result, with every score before
 * and after that one of them holds.
 */
function workbookOf(
  changes: readonly RescoringChange[],
  words: ExaminationsStrings["results"],
  called: Strings["scores"],
  { headings }: ListEntryStrings,
  language: Language,
): Promise<Blob> {
  const scores = new Map(
    changes.flatMap((change) =>
      change.scores.map((score) => [score.identifier, nameOf(score, called)]),
    ),
  );
  const cell = (value: Score["before"]): CellValue =>
    value && (numberOf(value) ?? shownValue(value, language, words));
  const columns = [
    headings.reference,
    headings.name,
    words.statuses.cancelled,
    words.changed.since,
    words.exportHeadings.attempt,
    ...[...scores.values(), words.rank].flatMap((name) => [
      words.changed.before(name),
      words.changed.after(name),
    ]),
  ];
  return writeWorkbook(
    columns,
    changes.map((change) => [
      change.reference,
      change.name,
      change.cancelled ? words.yes : words.no,
      change.changed_since ? words.yes : words.no,
      change.attempt_number ?? 1,
      ...[...scores.keys()].flatMap((identifier) => {
        const score = change.scores.find(
          (held) => held.identifier === identifier,
        );
        return [cell(score?.before), cell(score?.after)];
      }),
      change.rank?.before,
      change.rank?.after,
    ]),
    columns.map((_, place) => place > 3),
  );
}

/** Says what an examination was rescored with, by whom, when, and why. */
export function useCause(): (asked: RescoredWith) => string {
  const { actors } = useStrings();
  const { changed } = examinationsStrings.useStrings().results;
  const names = useActorNames();
  const language = useLanguage();
  return ({ kind, title, version, reason, asked_at: at, asked_by: who }) => {
    const time = shownMoment(at, language);
    const by = actorName(who, names, actors);
    return version === undefined
      ? changed.annulled(title, reason, time, by)
      : changed.by[kind](title, version, reason, time, by);
  };
}

/** The screen of what the last rescoring of the examination `id` changed. */
export function RescoringChanges({ id }: { readonly id: string }): ReactNode {
  const { scores } = useStrings();
  const words = examinationsStrings.useStrings().results;
  const list = listEntryStrings.useStrings();
  const cause = useCause();
  const language = useLanguage();
  const examination = useLoaded<ExaminationInFull>(`/v1/examinations/${id}`);
  const path = `/v1/examinations/${id}/rescoring/changes`;
  const changes = usePages<RescoringChange>(path);
  const [refusal, setRefusal] = useState<Refusal>();
  const { value } = examination;
  const atWork = useScoresAtWork(value);
  useWorkOnScores(atWork && "scores", examination, changes.reload);
  const parent = {
    to: `/examinations/${id}/results`,
    title: value?.title ?? words.title,
  };
  if (value === undefined) {
    return (
      <UnreadPage
        title={words.changed.title}
        parent={parent}
        refusal={examination.refusal}
      />
    );
  }
  const { last_rescoring: last } = value;
  if (last === undefined) {
    return (
      <Page
        title={words.changed.title}
        parent={parent}
        lead={<p>{atWork ?? words.changed.nothing}</p>}
      >
        <CohortScoresAwaited examination={value} />
      </Page>
    );
  }
  const { rescored_with: rescoredWith } = last;
  const ranks = value.rank === undefined ? undefined : last.ranks_changed;
  const hasChanges = last.scores_changed + last.ranks_changed > 0;
  const listsAny =
    hasChanges && (changes.rows?.length !== 0 || changes.hasOthers);
  const readers =
    listsAny && atWork === undefined && !awaitsCohortScores(value)
      ? readersOf(value)
      : undefined;
  const save = async () => {
    const every = await readEvery<RescoringChange>(`${path}?limit=100`);
    setRefusal(every.ok ? undefined : every);
    if (every.ok) {
      saveFile(
        await workbookOf(every.value, words, scores, list, language),
        `${words.changed.file} ${value.title}.xlsx`,
      );
    }
  };
  const number = new Intl.NumberFormat(language);
  const became = (score: Score) =>
    words.changed.became(
      shownValue(score.before, language, words),
      shownValue(score.after, language, words),
      isTotal(score) ? score.label : nameOf(score, scores),
    );
  const moved = ({ before, after }: NonNullable<RescoringChange["rank"]>) =>
    words.changed.became(
      before === undefined ? undefined : number.format(before),
      after === undefined ? undefined : number.format(after),
    );
  return (
    <Page
      title={words.changed.counts(last.scores_changed, ranks)}
      parent={parent}
      lead={
        <p>
          {[
            ...(atWork === undefined ? [] : [atWork]),
            ...(value.rescoring === undefined ? [] : [words.changed.ofBefore]),
            ...rescoredWith.map(cause),
            ...(rescoredWith.length > 1 ? [words.changed.together] : []),
            ...(readers === undefined ? [] : [words.changed[readers]]),
            ...(readers !== undefined && value.candidates_may_cancel
              ? [words.changed.cancelled]
              : []),
            ...(last.no_longer_listed === 0 || !listsAny
              ? []
              : [words.changed.noLongerListed(last.no_longer_listed)]),
          ].join(" ")}
        </p>
      }
      actions={
        listsAny ? (
          <Button onPress={save}>{words.changed.save}</Button>
        ) : undefined
      }
    >
      <CohortScoresAwaited examination={value} />
      <RefusalNotice refusal={refusal} />
      {hasChanges ? (
        <div className="staff-section">
          {last.passes_lost + last.passes_gained === 0 ||
          changes.rows?.length === 0 ? null : (
            <p>{words.changed.passes(last.passes_lost, last.passes_gained)}</p>
          )}
          <Listing
            label={words.changed.title}
            pages={changes}
            rowKey={({ attempt }) => attempt}
            emptyText={words.changed.left}
          >
            {({ attempt, attempt_number: made, name, reference, ...row }) => (
              <Row
                title={
                  <Link to={`/examinations/${id}/results/${attempt}`}>
                    {name}
                  </Link>
                }
                value={row.scores.filter(isTotal).map(became)}
              >
                <p>
                  {[
                    reference,
                    ...(made === undefined ? [] : [words.attemptNumber(made)]),
                    ...(row.rank === undefined
                      ? []
                      : [words.changed.rank(moved(row.rank))]),
                  ].join(", ")}
                </p>
                {row.cancelled ? <p>{words.statuses.cancelled}</p> : null}
                {row.changed_since ? <p>{words.changed.since}</p> : null}
                {row.scores
                  .filter(
                    (score) =>
                      !isTotal(score) &&
                      shownValue(score.before, language, words) !==
                        shownValue(score.after, language, words),
                  )
                  .map((score) => (
                    <p key={score.identifier}>{became(score)}</p>
                  ))}
              </Row>
            )}
          </Listing>
        </div>
      ) : null}
    </Page>
  );
}
