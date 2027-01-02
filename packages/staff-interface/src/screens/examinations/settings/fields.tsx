/**
 * The settings of an examination beside its title, its test, and its
 * window, in the order in which they act on a candidate. The screen that
 * creates an examination and the one that changes it show the same.
 */
import type { ExaminationInFull, Scope } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Link } from "../../../navigation/routing.tsx";
import { WhoMarks } from "../marking/markers.tsx";
import type { Offered } from "../offered.ts";
import { StandardisedNote } from "../standardised-note.tsx";
import { AdmissionFields, SafeExamBrowserField } from "./admission.tsx";
import { type FieldsProps, SettingsGroup } from "./group.tsx";
import { MarkingFields } from "./offer.tsx";
import { QuestionScreenFields } from "./question-screen.tsx";
import { RankField } from "./rank.tsx";
import {
  CancelField,
  CommentsField,
  NoSolutions,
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
  readonly scopes: readonly Scope[];
  /** Whether the staff member chooses who marks it. */
  readonly choosesMarkers?: boolean;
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
  // What releases results, or solutions, changes in a draft alone.
  const isDraft = examination === undefined || examination.state === "draft";
  const byReleasers = scopes.includes("results:release")
    ? undefined
    : words.releasedByReleasers;
  const releasedFixedBy = mayRelease(settings, scopes)
    ? undefined
    : words.releasedForPractice;
  // What candidates read and the rank stay once a result is released.
  const readsFixedBy =
    examination?.first_released_at === undefined
      ? undefined
      : words.fixedByRelease;
  return (
    <SettingsGroup title={words.results}>
      {isDraft ? <ReleasedField {...fields} fixedBy={releasedFixedBy} /> : null}
      {isDraft && settings.reads !== "nothing" ? (
        <CancelField {...fields} fixedBy={byReleasers} />
      ) : null}
      {
        // The sentence that creates an examination states it.
        examination === undefined ? null : (
          <ReadsField
            {...fields}
            fixedBy={readsFixedBy}
            withoutSolutions={
              !isDraft &&
              settings.released === "at_completion" &&
              examination.candidates_read !== "score_responses_and_solutions" &&
              !mayRelease(
                { ...settings, reads: "score_responses_and_solutions" },
                scopes,
              )
            }
          />
        )
      }
      {examination === undefined ? null : (
        <NoSolutions
          settings={settings}
          offered={offered.test}
          isDraft={isDraft}
        />
      )}
      {isDraft && settings.reads === "score_responses_and_solutions" ? (
        <SolutionsField {...fields} fixedBy={releasedFixedBy} />
      ) : null}
      <CommentsField {...fields} />
      <RankField {...fields} offered={offered} fixedBy={readsFixedBy} />
      <ReportsField
        {...fields}
        fixedBy={byReleasers}
        areIssued={
          examination?.score_reports === true &&
          examination.first_released_at !== undefined
        }
      />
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
      <StandardisedNote scores={examination.cohort_scores} />
    </SettingsGroup>
  );
}

/** The settings that the state of `examination` lets change. */
export function SettingsFields(props: SettingsFieldsProps): ReactNode {
  const {
    examination,
    offered,
    scopes,
    choosesMarkers = false,
    ...fields
  } = props;
  const words = examinationsStrings.useStrings().examinations;
  const state = examination?.state ?? "draft";
  const isDraft = state === "draft";
  const isInBrowser = examination?.safe_exam_browser === true;
  const readsContent = scopes.includes("content:read");
  return (
    <>
      {state === "closed" ? null : (
        <>
          <EndField {...fields} test={offered.test} />
          {isDraft ? <BreaksField {...fields} /> : null}
          {isDraft || isInBrowser ? (
            <SafeExamBrowserField
              {...fields}
              isFixed={!isDraft}
              {...(isInBrowser
                ? {
                    saved: {
                      id: examination.id,
                      keysInUse: isDraft
                        ? []
                        : (examination.browser_exam_keys ?? []),
                      showsQuitPassword: scopes.includes("invigilation:write"),
                      ...(examination.config_key === undefined
                        ? {}
                        : { configKey: examination.config_key }),
                    },
                  }
                : {})}
            />
          ) : null}
          {isDraft ? <AdmissionFields {...fields} /> : null}
          <QuestionScreenFields
            {...fields}
            isDraft={isDraft}
            isScheduleKept={
              !isDraft && examination?.part_schedule !== undefined
            }
            test={offered.test}
          />
        </>
      )}
      {isDraft || choosesMarkers ? (
        <SettingsGroup title={words.marking}>
          {isDraft ? <MarkingFields {...fields} /> : null}
          {examination !== undefined && choosesMarkers ? (
            <WhoMarks id={examination.id} />
          ) : null}
        </SettingsGroup>
      ) : null}
      <ResultsFields {...props} />
      {examination !== undefined && readsContent ? (
        <CohortScoresGroup examination={examination} />
      ) : null}
      {isDraft || examination?.score_board === true ? (
        <ScoreBoardField {...fields} id={examination?.id} scopes={scopes} />
      ) : null}
    </>
  );
}
