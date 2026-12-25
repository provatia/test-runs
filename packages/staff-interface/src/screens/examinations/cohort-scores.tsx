/**
 * The cohort scores of an examination: how its last computation ended, the
 * control that computes them again, and the scores it states, changed until
 * its first release (`specs/platform/staff-interface` "Settings of an
 * examination by when they act" and "Refused cohort scores stand first").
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
import { errorAt, type FieldRules, RefusalNotice } from "../../api/refusal.tsx";
import {
  Button,
  Notice,
  RadioGroup,
  TextField,
} from "../../components/index.ts";
import { useEntered, useRemoval } from "../../forms/form.tsx";
import { enteredPoints } from "../../language/entered-number.ts";
import { shownMoment } from "../../language/time.ts";
import {
  type ExaminationsStrings,
  examinationsStrings,
} from "../../locales/examinations/strings.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { useToast } from "../../toast.tsx";
import { changesWhole, type Reach } from "./reach.ts";
import { SavedForm } from "./saved-form.tsx";
import { FOLLOWED_AFTER_MILLISECONDS } from "./stage.ts";

/** A cohort score as it is entered, each number as its text. */
interface EnteredScore {
  readonly method: CohortScore["method"];
  readonly target: string;
  readonly source: string;
  readonly discrimination: string;
  readonly difficulty: string;
  readonly itemsOf: string;
  readonly mean: string;
  readonly deviation: string;
}

/** A score with nothing entered. */
const EMPTY: EnteredScore = {
  method: "standardised",
  target: "",
  source: "",
  discrimination: "",
  difficulty: "",
  itemsOf: "",
  mean: "500",
  deviation: "100",
};

/** `score` as it is entered. */
function entered(score: CohortScore): EnteredScore {
  return {
    method: score.method,
    target: score.target,
    source: score.source ?? "",
    discrimination: score.discrimination ?? "",
    difficulty: score.difficulty ?? "",
    itemsOf: score.items_of ?? "",
    mean: String(score.mean),
    deviation: String(score.standard_deviation),
  };
}

/** `score` as the API takes it; the API refuses what is wrong of it. */
function sent(score: EnteredScore): Record<string, unknown> {
  return {
    method: score.method,
    target: score.target.trim(),
    mean: enteredPoints(score.mean),
    standard_deviation: enteredPoints(score.deviation),
    ...(score.method === "standardised"
      ? { source: score.source.trim() }
      : {
          discrimination: score.discrimination.trim(),
          difficulty: score.difficulty.trim(),
        }),
    ...(score.itemsOf.trim() === "" ? {} : { items_of: score.itemsOf.trim() }),
  };
}

/** The rules of the fields of `count` scores, by their JSON pointers. */
function rulesOf(count: number, strings: ExaminationsStrings): FieldRules {
  const { rules } = strings.results.cohort;
  const members = [
    ["target", rules.target],
    ["source", rules.source],
    ["discrimination", rules.discrimination],
    ["difficulty", rules.difficulty],
    ["items_of", rules.itemsOf],
    ["mean", rules.mean],
    ["standard_deviation", rules.deviation],
  ] as const;
  const fields: [string, string][] = [["/cohort_scores", rules.scores]];
  for (let index = 0; index < count; index += 1) {
    for (const [member, rule] of members) {
      fields.push([`/cohort_scores/${String(index)}/${member}`, rule]);
    }
  }
  return Object.fromEntries(fields);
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
  const at = shownMoment(last.ended_at, language);
  return last.refusal === undefined
    ? words.written(at)
    : words.refusedAt(at, words.refusals[last.refusal.code]);
}

/** The form that changes the cohort scores of `examination`. */
function ScoresForm({
  examination,
  read,
}: {
  readonly examination: ExaminationInFull;
  /** What a change of the examination is made on, as it was read last. */
  readonly read: Read;
}): ReactNode {
  const strings = useStrings();
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.results.cohort;
  const saving = useOperation();
  const [isSaving, setIsSaving] = useState(false);
  const say = useToast();
  // The screen follows the examination: scores being entered stay as they
  // are, on the examination they were entered over.
  const [scores, setScores, enteredOver] = useEntered<readonly EnteredScore[]>(
    (examination.cohort_scores ?? []).map(entered),
    { tag: read.tag, isStale: saving.refusal?.status === 412 },
  );
  const rules = rulesOf(scores.length, areaStrings);
  const [list, onRemoval] = useRemoval<HTMLDivElement>();
  const change = (index: number, changed: Partial<EnteredScore>) => {
    setScores(
      scores.map((score, at) =>
        at === index ? { ...score, ...changed } : score,
      ),
    );
  };
  const save = async () => {
    setIsSaving(true);
    const saved = await saving.send<Examination>(
      "PATCH",
      `/v1/examinations/${examination.id}`,
      {
        body: { cohort_scores: scores.map(sent) },
        mediaType: "application/merge-patch+json",
        changes: { ...read, tag: enteredOver },
      },
    );
    if (saved !== undefined) {
      setScores((saved.value.cohort_scores ?? []).map(entered));
      say(strings.saved);
      // The next change is made on what this one made of them.
      await read.renew();
    }
    setIsSaving(false);
  };
  const field = (index: number, member: string) =>
    errorAt(saving.refusal, rules, `/cohort_scores/${String(index)}/${member}`);
  return (
    <SavedForm
      layout="column"
      operation={saving}
      rules={rules}
      isSaving={isSaving}
      buttons={
        <Button variant="primary" type="submit">
          {words.save}
        </Button>
      }
      onSubmit={() => {
        // The operation shows a refusal, and never rejects.
        void save();
      }}
    >
      <div ref={list} className="staff-section">
        {scores.length === 0 ? <p>{words.none}</p> : null}
        {scores.map((score, index) => {
          const number = index + 1;
          return (
            <fieldset key={index} className="staff-group">
              <legend>{words.scoreNumber(number)}</legend>
              <RadioGroup<CohortScore["method"]>
                label={words.methodLabel}
                options={[
                  { value: "standardised", label: words.standardised },
                  { value: "irt_2pl", label: words.irt_2pl },
                ]}
                value={score.method}
                onChange={(method) => {
                  change(index, { method });
                }}
              />
              <TextField
                label={words.target}
                value={score.target}
                onChange={(target) => {
                  change(index, { target });
                }}
                {...field(index, "target")}
              />
              {score.method === "standardised" ? (
                <TextField
                  label={words.source}
                  value={score.source}
                  onChange={(source) => {
                    change(index, { source });
                  }}
                  {...field(index, "source")}
                />
              ) : (
                <>
                  <TextField
                    label={words.discrimination}
                    value={score.discrimination}
                    onChange={(discrimination) => {
                      change(index, { discrimination });
                    }}
                    {...field(index, "discrimination")}
                  />
                  <TextField
                    label={words.difficulty}
                    value={score.difficulty}
                    onChange={(difficulty) => {
                      change(index, { difficulty });
                    }}
                    {...field(index, "difficulty")}
                  />
                </>
              )}
              <TextField
                label={words.itemsOf}
                description={words.itemsOfDescription}
                value={score.itemsOf}
                onChange={(itemsOf) => {
                  change(index, { itemsOf });
                }}
                {...field(index, "items_of")}
              />
              <TextField
                label={words.mean}
                inputMode="decimal"
                value={score.mean}
                onChange={(mean) => {
                  change(index, { mean });
                }}
                {...field(index, "mean")}
              />
              <TextField
                label={words.deviation}
                inputMode="decimal"
                value={score.deviation}
                onChange={(deviation) => {
                  change(index, { deviation });
                }}
                {...field(index, "standard_deviation")}
              />
              <Button
                variant="text"
                onPress={() => {
                  onRemoval(() => {
                    setScores(scores.filter((_, at) => at !== index));
                  });
                }}
              >
                {words.remove(number)}
              </Button>
            </fieldset>
          );
        })}
        <Button
          onPress={() => {
            setScores([...scores, EMPTY]);
          }}
        >
          {words.add}
        </Button>
      </div>
    </SavedForm>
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
          <Button
            isDisabled={scoring?.computing === true}
            onPress={() => {
              // The operation shows a refusal, and never rejects.
              void ask();
            }}
          >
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
    <Page title={title} parent={parent} lead={<p>{words.explanation}</p>}>
      <RefusalNotice refusal={refusal} />
      {(value.cohort_scores ?? []).length === 0 ? null : (
        <LastComputation
          examination={value}
          mayAsk={scopes.includes("results:write")}
          onAsked={reload}
        />
      )}
      {changes ? (
        <section className="staff-section">
          <h2>{words.scores}</h2>
          {value.first_released_at === undefined ? (
            <ScoresForm examination={value} read={{ tag, renew }} />
          ) : (
            <p>{areaStrings.examinations.fixedByRelease}</p>
          )}
        </section>
      ) : null}
    </Page>
  );
}
