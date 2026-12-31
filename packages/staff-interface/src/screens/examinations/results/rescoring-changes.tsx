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

import { readEvery, usePages } from "../../../api/lists.ts";
import { useLoaded } from "../../../api/loading.ts";
import { type Refusal, RefusalNotice } from "../../../api/refusal.tsx";
import { Button, Row } from "../../../components/index.ts";
import { saveFile } from "../../../forms/file-button.tsx";
import { Listing } from "../../../lists/listing.tsx";
import type { Language } from "../../../locales/locale.ts";
import { useLanguage } from "../../../locales/localization.tsx";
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
import { shownValue } from "./values.tsx";

/** A score before and after. */
type Score = RescoringChange["scores"][number];

/** Whether a score is that of the whole test. */
function isTotal({ identifier }: Score): boolean {
  return identifier === "SCORE";
}

/** What the score `score` is called. */
function nameOf(score: Score, words: ExaminationsStrings["results"]): string {
  return score.label ?? (isTotal(score) ? words.total : score.identifier);
}

/**
 * The workbook of `changes`: a row for each result, with every score before
 * and after that one of them holds.
 */
function workbookOf(
  changes: readonly RescoringChange[],
  words: ExaminationsStrings["results"],
  { headings }: ListEntryStrings,
  language: Language,
): Promise<Blob> {
  const scores = new Map(
    changes.flatMap((change) =>
      change.scores.map((score) => [score.identifier, nameOf(score, words)]),
    ),
  );
  const cell = (value: Score["before"]): CellValue =>
    value && (numberOf(value) ?? shownValue(value, language, words));
  const columns = [
    headings.reference,
    headings.name,
    words.statuses.cancelled,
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
    columns.map((_, place) => place > 2),
  );
}

/** The screen of what the last rescoring of the examination `id` changed. */
export function RescoringChanges({ id }: { readonly id: string }): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const list = listEntryStrings.useStrings();
  const language = useLanguage();
  const examination = useLoaded<ExaminationInFull>(`/v1/examinations/${id}`);
  const path = `/v1/examinations/${id}/rescoring/changes`;
  const changes = usePages<RescoringChange>(path);
  const [refusal, setRefusal] = useState<Refusal>();
  const { value } = examination;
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
        lead={<p>{words.changed.nothing}</p>}
      />
    );
  }
  const { rescored_with: rescoredWith } = last;
  const ranks = value.rank === undefined ? undefined : last.ranks_changed;
  const hasChanges = last.scores_changed + last.ranks_changed > 0;
  const save = async () => {
    const every = await readEvery<RescoringChange>(`${path}?limit=100`);
    setRefusal(every.ok ? undefined : every);
    if (every.ok) {
      saveFile(
        await workbookOf(every.value, words, list, language),
        `${words.changed.file} ${value.title}.xlsx`,
      );
    }
  };
  const cause = ({ kind, title, version, reason, ...asked }: RescoredWith) => {
    const time = shownMoment(asked.asked_at, language);
    return version === undefined
      ? words.changed.annulled(title, reason, time, asked.asked_by)
      : words.changed.by[kind](title, version, reason, time, asked.asked_by);
  };
  const number = new Intl.NumberFormat(language);
  const became = ({ before, after }: Score) =>
    words.changed.became(
      shownValue(before, language, words),
      shownValue(after, language, words),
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
            ...rescoredWith.map(cause),
            ...(rescoredWith.length > 1 ? [words.changed.together] : []),
            ...(value.candidates_read === "nothing"
              ? []
              : value.first_released_at === undefined
                ? [words.changed.unseen]
                : [words.changed.seen]),
          ].join(" ")}
        </p>
      }
      actions={
        hasChanges ? (
          <Button onPress={save}>{words.changed.save}</Button>
        ) : undefined
      }
    >
      <RefusalNotice refusal={refusal} />
      {hasChanges ? (
        <div className="staff-section">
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
                {row.scores
                  .filter(
                    (score) =>
                      !isTotal(score) &&
                      shownValue(score.before, language, words) !==
                        shownValue(score.after, language, words),
                  )
                  .map((score) => (
                    <p key={score.identifier}>
                      {nameOf(score, words)}: {became(score)}
                    </p>
                  ))}
              </Row>
            )}
          </Listing>
        </div>
      ) : null}
    </Page>
  );
}
