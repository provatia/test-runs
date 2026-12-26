/**
 * The cohort scores of an examination: how its last computation ended, the
 * control that computes them again, and the scores it states, which a file
 * replaces until its first release
 * (`specs/platform/staff-interface/examinations` "Cohort scores read, and
 * taken from a file" and "Refused cohort scores stand first").
 */
import type {
  CohortScore,
  CohortScoring,
  Examination,
  ExaminationInFull,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useLoaded } from "../../api/loading.ts";
import { type Read, useOperation } from "../../api/operation.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import { Button, FileField, Notice, Table } from "../../components/index.ts";
import { Form } from "../../forms/form.tsx";
import { headingAfter } from "../../heading.ts";
import { sentenceCase } from "../../language/sentence-case.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import {
  type ExaminationsStrings,
  examinationsStrings,
} from "../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { shownAt } from "../../time/shown.ts";
import { useToast } from "../../toast.tsx";
import { changesWhole, type Reach } from "./reach.ts";
import { FOLLOWED_AFTER_MILLISECONDS } from "./stage.ts";

/** Whether `each`, read from a file, can be shown as a cohort score. */
function isScore(each: unknown): each is CohortScore {
  return (
    typeof each === "object" &&
    each !== null &&
    "target" in each &&
    Object.values(each).every((value) =>
      ["number", "string"].includes(typeof value),
    )
  );
}

/** The cohort scores that `text`, of a file, lists, if it lists any. */
function scoresIn(text: string): readonly CohortScore[] | undefined {
  try {
    const read: unknown = JSON.parse(text);
    return Array.isArray(read) && read.length > 0 && read.every(isScore)
      ? read
      : undefined;
  } catch {
    return undefined;
  }
}

/** What the scores `chosen` change of those `held`, in words. */
function changesOf(
  held: readonly CohortScore[],
  chosen: readonly CohortScore[],
  words: ExaminationsStrings["results"]["cohort"],
): string {
  const stated = (scores: readonly CohortScore[]) =>
    new Map(
      scores.map((score) => [
        score.target,
        JSON.stringify(Object.entries(score).toSorted()),
      ]),
    );
  const [before, after] = [stated(held), stated(chosen)];
  const targets = (of: typeof before, isOne: (target: string) => boolean) =>
    [...of.keys()].filter(isOne).join(", ");
  const changed = targets(
    after,
    (target) => before.has(target) && before.get(target) !== after.get(target),
  );
  const added = targets(after, (target) => !before.has(target));
  const leftOut = targets(before, (target) => !after.has(target));
  return (
    [
      changed && words.changes(changed),
      added && words.adds(added),
      leftOut && words.leavesOut(leftOut),
    ]
      .filter((said) => said !== "")
      .join(" ") || words.unchanged
  );
}

/** How the last computation of `scoring` ended, in words. */
function computationOf(
  scoring: CohortScoring | undefined,
  strings: ExaminationsStrings,
  language: ReturnType<typeof useLanguage>,
): string {
  const words = strings.results.cohort;
  const last = scoring?.last_computation;
  if (scoring?.computing === true) {
    return words.computing;
  }
  if (last === undefined) {
    return words.notYet;
  }
  const at = shownAt(last.ended_at, language);
  return last.refusal === undefined
    ? words.written(at)
    : words.refusedAt(
        sentenceCase(at, language),
        words.refusals[last.refusal.code],
      );
}

/** The cohort scores `scores`, each in a row of the table `label` names. */
function Scores({
  label,
  scores,
}: {
  readonly label: string;
  readonly scores: readonly CohortScore[];
}): ReactNode {
  const words = examinationsStrings.useStrings().results.cohort;
  if (scores.length === 0) {
    return <p>{words.none}</p>;
  }
  return (
    <Table<CohortScore>
      label={label}
      columns={[
        {
          id: "target",
          name: words.target,
          isRowHeader: true,
          cell: ({ target }) => <code>{target}</code>,
        },
        {
          id: "computed",
          name: words.computed,
          cell: ({ source, discrimination = "", difficulty = "" }) =>
            source === undefined
              ? words.ability(discrimination, difficulty)
              : words.standardises(source),
        },
        {
          id: "items_of",
          name: words.itemsOf,
          cell: ({ items_of: part }) =>
            part === undefined ? words.wholeTest : <code>{part}</code>,
        },
        { id: "mean", name: words.mean, cell: ({ mean }) => mean },
        {
          id: "deviation",
          name: words.deviation,
          cell: ({ standard_deviation: deviation }) => deviation,
        },
      ]}
      rows={scores}
      rowKey={({ target }) => target}
    />
  );
}

/** The file whose scores take the place of those of `examination`. */
function ScoresFile({
  examination,
  read,
}: {
  readonly examination: ExaminationInFull;
  /** What a change of the examination is made on, as it was read last. */
  readonly read: Read;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().results.cohort;
  const saving = useOperation();
  const say = useToast();
  const [file, setFile] = useState<{
    readonly name: string;
    readonly scores: readonly CohortScore[] | undefined;
  }>();
  const { name, scores } = file ?? {};
  const held = examination.cohort_scores ?? [];
  const choose = async (chosen: File) => {
    // What was refused of the file before is not said of this one.
    saving.refuse();
    // A file the browser cannot read lists nothing either.
    const text = await chosen.text().catch(() => "");
    setFile({ name: chosen.name, scores: scoresIn(text) });
  };
  const save = async () => {
    const focusAfter = headingAfter();
    const saved = await saving.send<Examination>(
      "PATCH",
      `/v1/examinations/${examination.id}`,
      {
        body: { cohort_scores: scores },
        mediaType: "application/merge-patch+json",
        changes: read,
      },
    );
    if (saved !== undefined) {
      await read.renew();
      setFile(undefined);
      say(strings.saved);
      focusAfter();
    }
  };
  return (
    <Form
      operation={saving}
      rules={{ invalid_request: words.refusedFile }}
      onSubmit={save}
    >
      <FileField
        label={strings.files.choose}
        emptyText={strings.files.none}
        description={words.file}
        acceptedFileTypes={[".json", "application/json"]}
        {...(name === undefined ? {} : { fileName: name })}
        {...(name !== undefined && scores === undefined
          ? { errorMessage: words.fileRule }
          : {})}
        onSelect={choose}
      />
      {name === undefined || scores === undefined ? null : (
        <>
          <Notice>
            <p>{words.ofFile}</p>
            {held.length === 0 ? null : <p>{changesOf(held, scores, words)}</p>}
          </Notice>
          <Scores label={name} scores={scores} />
          <Button variant="primary" type="submit">
            {words.use}
          </Button>
        </>
      )}
    </Form>
  );
}

/** The last computation of `examination`, and the control that asks again. */
function LastComputation({
  examination,
  mayAsk,
  onAsked,
}: {
  readonly examination: ExaminationInFull;
  /** Whether the staff member may compute them again. */
  readonly mayAsk: boolean;
  readonly onAsked: () => void;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.results.cohort;
  const language = useLanguage();
  const asking = useOperation();
  const say = useToast();
  const scoring = examination.cohort_scoring;
  const ask = async () => {
    const answer = await asking.send<CohortScoring>(
      "POST",
      `/v1/examinations/${examination.id}/cohort-scoring`,
    );
    if (answer !== undefined) {
      say(words.asked);
      onAsked();
    }
  };
  const awaiting = asking.refusal?.problem?.code === "result_not_final";
  const marked = asking.refusal?.problem as
    { readonly attempts?: readonly string[] } | undefined;
  return (
    <section className="staff-section">
      <h2>{words.lastComputation}</h2>
      <p role="status">{computationOf(scoring, areaStrings, language)}</p>
      {mayAsk && examination.state === "closed" ? (
        <>
          <p>{words.withoutWithdrawn}</p>
          <Button isDisabled={scoring?.computing === true} onPress={ask}>
            {words.computeAgain}
          </Button>
        </>
      ) : null}
      {awaiting ? (
        <Notice tone="error">
          {words.awaitingMarks(marked?.attempts?.length ?? 0)}
        </Notice>
      ) : (
        <RefusalNotice refusal={asking.refusal} />
      )}
    </section>
  );
}

/** The screen of the cohort scores of the examination `id`. */
export function CohortScores({
  id,
  me,
}: {
  readonly id: string;
  readonly me: Reach;
}): ReactNode {
  const strings = useStrings();
  const areaStrings = examinationsStrings.useStrings();
  const { scopes } = me;
  const words = areaStrings.results.cohort;
  const { value, tag, refusal, reload, renew } = useLoaded<ExaminationInFull>(
    `/v1/examinations/${id}`,
    { followedAfter: FOLLOWED_AFTER_MILLISECONDS },
  );
  const parent = {
    to: `/examinations/${id}`,
    title: value?.title ?? strings.areas.examinations,
  };
  const title = areaStrings.examinations.cohortScores;
  if (value === undefined) {
    return <UnreadPage title={title} parent={parent} refusal={refusal} />;
  }
  const changes = changesWhole(me, value) && scopes.includes("content:read");
  return (
    <Page
      title={title}
      parent={parent}
      lead={
        <p>
          {words.explanation} {areaStrings.examinations.standardisedCompare}
        </p>
      }
    >
      <RefusalNotice refusal={refusal} />
      {(value.cohort_scores ?? []).length === 0 ? null : (
        <LastComputation
          examination={value}
          mayAsk={scopes.includes("results:write")}
          onAsked={reload}
        />
      )}
      <section className="staff-section">
        <h2>{words.scores}</h2>
        <Scores label={words.scores} scores={value.cohort_scores ?? []} />
        {!changes ? null : value.first_released_at === undefined ? (
          <ScoresFile examination={value} read={{ tag, renew }} />
        ) : (
          <p>{areaStrings.examinations.fixedByRelease}</p>
        )}
      </section>
    </Page>
  );
}
