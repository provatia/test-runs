/**
 * The settings of an examination beside its title, its test, and its
 * window, in the order in which they act on a candidate. The screen that
 * creates an examination and the one that changes it show the same.
 */
import type { ExaminationInFull, Scope } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { Link } from "../../../navigation/routing.tsx";
import type { Offered } from "../offered.ts";
import { AdmissionField, SafeExamBrowserField } from "./admission.tsx";
import { type FieldsProps, SettingsGroup } from "./group.tsx";
import { FormsFields, MarkingFields, SettingsContext } from "./offer.tsx";
import { QuestionScreenFields } from "./question-screen.tsx";
import { RankField } from "./rank.tsx";
import {
  CancelField,
  CommentsField,
  ReadsField,
  ReleasedField,
  ReportsField,
  ScoreBoardField,
  SolutionsField,
} from "./results.tsx";
import { mayRelease } from "./settings.ts";
import { BreaksField, EndField } from "./times.tsx";

/** What the fields show and change, for whom, and of what. */
type SettingsFieldsProps = FieldsProps & {
  /** The examination, once it is created. */
  readonly examination?: ExaminationInFull;
  readonly offered: Offered;
  /** The scopes of the staff member. */
  readonly scopes: readonly Scope[];
};

/** What candidates see of their results, their rank, and their reports. */
function ResultsFields({
  examination,
  offered,
  scopes,
  ...fields
}: SettingsFieldsProps): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const { settings } = fields;
  const releases = scopes.includes("results:release");
  const byReleasers = releases ? undefined : words.releasedByReleasers;
  // What releases results, or solutions, changes in a draft alone.
  const published =
    examination === undefined || examination.state === "draft"
      ? undefined
      : words.publishedFixed;
  const releasedFixedBy =
    published ??
    (mayRelease(settings, scopes) ? undefined : words.releasedForPractice);
  const releaseFixedBy = published ?? byReleasers;
  // What candidates read and the rank stay once a result is released.
  const readsFixedBy =
    examination?.first_released_at === undefined
      ? undefined
      : words.fixedByRelease;
  return (
    <SettingsGroup title={words.results}>
      <ReleasedField
        {...fields}
        fixedBy={releasedFixedBy}
        isPublished={published !== undefined}
      />
      {settings.reads === "nothing" || published !== undefined ? null : (
        <CancelField {...fields} fixedBy={releaseFixedBy} />
      )}
      {
        // The sentence that creates an examination states it.
        examination === undefined ? null : (
          <ReadsField
            {...fields}
            fixedBy={readsFixedBy}
            withoutSolutions={
              published !== undefined &&
              settings.released === "at_completion" &&
              mayRelease(settings, scopes) &&
              !mayRelease(
                { ...settings, reads: "score_responses_and_solutions" },
                scopes,
              )
            }
          />
        )
      }
      {settings.reads === "score_responses_and_solutions" ? (
        <SolutionsField {...fields} fixedBy={releasedFixedBy} />
      ) : null}
      <CommentsField {...fields} />
      <RankField {...fields} offered={offered} fixedBy={readsFixedBy} />
      <ReportsField {...fields} fixedBy={byReleasers} />
    </SettingsGroup>
  );
}

/** How many cohort scores `examination` states, and the way to them. */
function CohortScoresGroup({
  examination,
}: {
  readonly examination: ExaminationInFull;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  return (
    <SettingsGroup title={words.cohortScores}>
      <p>
        {words.cohortStated((examination.cohort_scores ?? []).length)}{" "}
        {examination.first_released_at === undefined ? (
          <Link to={`/examinations/${examination.id}/cohort-scores`}>
            {words.changeCohortScores}
          </Link>
        ) : (
          words.fixedByRelease
        )}
      </p>
    </SettingsGroup>
  );
}

/** The settings, each as far as the state of `examination` lets it change. */
export function SettingsFields(props: SettingsFieldsProps): ReactNode {
  const { examination, offered, scopes, ...fields } = props;
  const state = examination?.state ?? "draft";
  const isFixed = state !== "draft";
  const readsContent = scopes.includes("content:read");
  return (
    <>
      {state === "closed" ? null : <EndField {...fields} />}
      <BreaksField {...fields} isFixed={isFixed} />
      <SafeExamBrowserField
        {...fields}
        isFixed={isFixed}
        {...(examination?.safe_exam_browser === true && state !== "closed"
          ? {
              saved: {
                id: examination.id,
                showsQuitPassword: scopes.includes("invigilation:write"),
                ...(examination.config_key === undefined
                  ? {}
                  : { configKey: examination.config_key }),
              },
            }
          : {})}
      />
      <AdmissionField {...fields} isFixed={isFixed} />
      <QuestionScreenFields
        {...fields}
        state={state}
        offered={examination?.offered_needs ?? []}
        {...(state === "closed" ? {} : { parts: offered.test?.parts ?? [] })}
      />
      <FormsFields {...fields} isFixed={isFixed} listsLinking={readsContent} />
      {state === "closed" ? null : (
        <SettingsContext
          {...fields}
          isDeclared={
            // Of a test that cannot be read, any may be needed.
            offered.test?.declares_context_variables ??
            fields.settings.test !== ""
          }
        />
      )}
      {isFixed ? null : <MarkingFields {...fields} />}
      <ResultsFields {...props} />
      {examination !== undefined && readsContent ? (
        <CohortScoresGroup examination={examination} />
      ) : null}
      <ScoreBoardField
        {...fields}
        id={examination?.id}
        state={state}
        scopes={scopes}
      />
    </>
  );
}
