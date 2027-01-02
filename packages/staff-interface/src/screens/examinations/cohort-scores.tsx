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
  ComparedScore,
  Examination,
  ExaminationInFull,
  ReleaseCounts,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useLoaded } from "../../api/loading.ts";
import {
  type Operation,
  type Read,
  useOperation,
} from "../../api/operation.ts";
import { errorAt, type FieldRules, RefusalNotice } from "../../api/refusal.tsx";
import {
  Button,
  FileField,
  Modal,
  Notice,
  Table,
  TextField,
} from "../../components/index.ts";
import { Form } from "../../forms/form.tsx";
import { headingAfter } from "../../heading.ts";
import { sentenceCase } from "../../language/sentence-case.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import {
  type ExaminationsStrings,
  examinationsStrings,
} from "../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { Link } from "../../navigation/routing.tsx";
import { shownAt } from "../../time/shown.ts";
import { useToast } from "../../toast.tsx";
import { LackingResult } from "../lacking-result.tsx";
import { changesWhole, type Reach } from "./reach.ts";
import { awaitsCohortScores } from "./results/scores-at-work.tsx";
import { FOLLOWED_AFTER_MILLISECONDS } from "./stage.ts";
import { howStandardised } from "./standardised.ts";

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
  { computing, last_computation: last }: CohortScoring,
  strings: ExaminationsStrings,
  language: ReturnType<typeof useLanguage>,
): string {
  const words = strings.results.cohort;
  if (computing) {
    return words.computing;
  }
  if (last === undefined) {
    return words.onceClosed;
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
  const number = new Intl.NumberFormat(useLanguage(), {
    maximumFractionDigits: 20,
  });
  // A file may leave one out, or hold a text in its place.
  const shown = (held: number | string | undefined) =>
    typeof held === "number" ? number.format(held) : held;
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
        {
          id: "mean",
          name: words.mean,
          cell: ({ mean }) => shown(mean),
        },
        {
          id: "deviation",
          name: words.deviation,
          cell: ({ standard_deviation: deviation }) => shown(deviation),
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

/** The number of candidates below which a standardised score says little. */
const FEW = 30;

/**
 * How many candidates the standardised scores of `scores` compare, if there are
 * any, and how each is computed over those `compared`.
 */
function Compared({
  scores,
  compared,
}: {
  readonly scores: readonly CohortScore[];
  readonly compared: readonly ComparedScore[];
}): ReactNode {
  const words = examinationsStrings.useStrings().results.cohort;
  const language = useLanguage();
  // A test part or section that nobody was given has no score to compare.
  const held = compared.filter(({ candidates }) => candidates > 0);
  if (held.length === 0) {
    return null;
  }
  const counts = held.map(({ candidates }) => candidates);
  const least = Math.min(...counts);
  return (
    <>
      <p>
        {words.compares(least, Math.max(...counts))}
        {least < FEW ? ` ${words.comparesFew(FEW)}` : null}
      </p>
      <ul>
        {held.map((one) => {
          const score = scores.find(({ target }) => target === one.target);
          return score === undefined ? null : (
            <li key={one.target}>
              <code>{one.target}</code>:{" "}
              {howStandardised(score, one, words, language)}
            </li>
          );
        })}
      </ul>
    </>
  );
}

/** The lines the reason starts with. */
const REASON_LINES = 2;

/**
 * Asks why released cohort scores are computed again, `released` of them where
 * it is known, and has `onAsk` ask for it by `asking`.
 */
function AskingWhy({
  id,
  released,
  asking,
  rules,
  onAsk,
  onClose,
}: {
  /** The examination. */
  readonly id: string;
  readonly released: number | undefined;
  readonly asking: Operation;
  readonly rules: FieldRules;
  readonly onAsk: (reason: string) => Promise<void>;
  readonly onClose: () => void;
}): ReactNode {
  const { cancel } = useStrings();
  const { cohort: words, reason: label } =
    examinationsStrings.useStrings().results;
  const [reason, setReason] = useState("");
  return (
    <Modal
      title={words.computeAgainTitle}
      question={<p>{words.computeAgainConsequences(released)}</p>}
      onCancel={onClose}
    >
      <Form operation={asking} rules={rules} onSubmit={() => onAsk(reason)}>
        <TextField
          label={label}
          description={words.reasonDescription}
          name="reason"
          lines={REASON_LINES}
          isRequired
          value={reason}
          onChange={setReason}
          {...errorAt(asking.refusal, rules, "/reason")}
        />
        <LackingResult examination={id} refusal={asking.refusal} />
        <div className="provatia-dialog-actions">
          <Button type="submit" variant="primary">
            {words.computeAgain}
          </Button>
          <Button onPress={onClose}>{cancel}</Button>
        </div>
      </Form>
    </Modal>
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
  const [asksWhy, setAsksWhy] = useState(false);
  const say = useToast();
  const isReleased = examination.first_released_at !== undefined;
  const scoring: CohortScoring = examination.cohort_scoring ?? {
    computing: false,
    scales: [],
  };
  const since = scoring.refused_since;
  const last = scoring.last_computation;
  const refused = last?.refusal ?? since;
  const counts = useLoaded<ReleaseCounts>(
    mayAsk && isReleased
      ? `/v1/examinations/${examination.id}/release`
      : undefined,
  );
  const marked = asking.refusal?.problem as
    { readonly attempts?: readonly string[] } | undefined;
  const rules = {
    ...areaStrings.results.asking.rules,
    result_not_final: words.awaitingMarks(marked?.attempts?.length ?? 0),
  };
  const ask = async (reason?: string) => {
    const answer = await asking.answerTo<CohortScoring>(
      "POST",
      `/v1/examinations/${examination.id}/cohort-scoring`,
      reason === undefined ? {} : { body: { reason } },
    );
    if (answer?.ok === true) {
      setAsksWhy(false);
      say(words.asked);
      onAsked();
    } else if (
      reason === undefined &&
      errorAt(answer, rules, "/reason").errorMessage !== undefined
    ) {
      // A result has been released since the page was read.
      asking.refuse();
      setAsksWhy(true);
      onAsked();
    }
  };
  return (
    <section className="staff-section">
      <h2>{words.lastComputation}</h2>
      <p role="status">{computationOf(scoring, areaStrings, language)}</p>
      {last === undefined ? null : (
        <Compared
          scores={examination.cohort_scores ?? []}
          compared={last.compared}
        />
      )}
      {last !== undefined && last.bounded > 0 ? (
        <p>{words.bounded(last.bounded)}</p>
      ) : null}
      {awaitsCohortScores(examination) ? <p>{words.awaited}</p> : null}
      {since === undefined ? null : (
        <p>{words.refusedSince(words.refusals[since.code])}</p>
      )}
      {refused?.code === "source_missing" ? <p>{words.give}</p> : null}
      {refused?.attempt === undefined ? null : (
        <Link to={`/examinations/${examination.id}/results/${refused.attempt}`}>
          {words.itsResult}
        </Link>
      )}
      {mayAsk && examination.state === "closed" ? (
        <>
          <p>{words.withoutWithdrawn}</p>
          <Button
            isDisabled={scoring.computing}
            onPress={isReleased ? () => setAsksWhy(true) : () => ask()}
          >
            {words.computeAgain}
          </Button>
        </>
      ) : null}
      {asksWhy ? (
        <AskingWhy
          id={examination.id}
          released={counts.value?.released}
          asking={asking}
          rules={rules}
          onAsk={ask}
          onClose={() => {
            asking.refuse();
            setAsksWhy(false);
          }}
        />
      ) : (
        <>
          <RefusalNotice refusal={asking.refusal} rules={rules} isAlone />
          <LackingResult
            examination={examination.id}
            refusal={asking.refusal}
          />
        </>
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
  // Each is computed as its attempt is completed, and all once it is closed.
  const isOfEach = value.results_released === "at_completion";
  return (
    <Page
      title={title}
      parent={parent}
      lead={
        <p>
          {isOfEach
            ? words.ofEach
            : `${words.explanation} ${areaStrings.examinations.standardisedCompare}`}
        </p>
      }
    >
      <RefusalNotice refusal={refusal} />
      {(value.cohort_scores ?? []).length === 0 ||
      (isOfEach && value.state !== "closed") ? null : (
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
          <ScoresFile examination={value} read={{ value, tag, renew }} />
        ) : (
          <p>{areaStrings.examinations.fixedByRelease}</p>
        )}
      </section>
    </Page>
  );
}
