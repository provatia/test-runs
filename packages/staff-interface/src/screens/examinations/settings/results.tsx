/** What candidates see of their results, and when. */
import type {
  CandidatesRead,
  ExaminationState,
  ResultsReleased,
  Scope,
  SolutionsShown,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { errorAt } from "../../../api/refusal.tsx";
import {
  Checkbox,
  CopyField,
  Notice,
  RadioGroup,
  Select,
} from "../../../components/index.ts";
import { useStrings } from "../../../locales/localization.tsx";
import {
  type ExaminationsStrings,
  examinationsStrings,
} from "../../../locales/part-strings.ts";
import { type FieldsProps, Fixed, SettingsGroup } from "./group.tsx";
import { READS, type Settings } from "./settings.ts";

/**
 * What candidates see once their results are released; `fixedBy` gives why
 * it no longer changes, and `withoutSolutions` whether only an author, or who may
 * release results, adds the solutions.
 */
export function ReadsField({
  settings,
  rules,
  refusal,
  onChange,
  fixedBy,
  withoutSolutions,
}: FieldsProps & {
  readonly fixedBy: string | undefined;
  readonly withoutSolutions: boolean;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  if (fixedBy !== undefined) {
    return (
      <Fixed label={words.candidatesRead} reason={fixedBy}>
        <p>{words.reads[settings.reads]}</p>
      </Fixed>
    );
  }
  return (
    <Select<CandidatesRead>
      label={words.candidatesRead}
      {...(withoutSolutions ? { description: words.solutionsByReleasers } : {})}
      options={READS.filter(
        (read) => !withoutSolutions || read !== "score_responses_and_solutions",
      ).map((read) => ({
        value: read,
        label: words.reads[read],
      }))}
      value={settings.reads}
      onChange={(reads) => onChange({ ...settings, reads })}
      {...errorAt(refusal, rules, "/candidates_read")}
    />
  );
}

/** Whether candidates may cancel their result, by `settings`, in words. */
function cancelling(
  { mayCancel }: Settings,
  { cancelling: said }: ExaminationsStrings["examinations"],
): string {
  return mayCancel ? said.offered : said.notOffered;
}

/**
 * When candidates see their results; `fixedBy` gives why it is fixed. As
 * published, whether they may cancel one is said with it, for one reason.
 */
export function ReleasedField({
  settings,
  rules,
  refusal,
  onChange,
  fixedBy,
  isPublished,
}: FieldsProps & {
  readonly fixedBy: string | undefined;
  readonly isPublished: boolean;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  if (fixedBy !== undefined) {
    return (
      <Fixed label={words.released} reason={fixedBy}>
        <p>{words.releasedWhen[settings.released]}</p>
        {isPublished && settings.reads !== "nothing" ? (
          <p>{cancelling(settings, words)}</p>
        ) : null}
      </Fixed>
    );
  }
  return (
    <RadioGroup<ResultsReleased>
      label={words.released}
      options={(["by_staff", "at_completion"] as const).map((released) => ({
        value: released,
        label: words.releasedWhen[released],
      }))}
      value={settings.released}
      onChange={(released) =>
        onChange({
          ...settings,
          released,
          // Staff release the solutions with the results.
          solutions: released === "by_staff" ? "at_close" : settings.solutions,
        })
      }
      {...errorAt(refusal, rules, "/results_released")}
    />
  );
}

/**
 * Whether candidates may cancel their result, which only who may release
 * results changes, and only in a draft; `fixedBy` gives why it is fixed.
 */
export function CancelField({
  settings,
  rules,
  refusal,
  onChange,
  fixedBy,
}: FieldsProps & { readonly fixedBy: string | undefined }): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  if (fixedBy !== undefined) {
    return (
      <Fixed reason={fixedBy}>
        <p>{cancelling(settings, words)}</p>
      </Fixed>
    );
  }
  return (
    <Checkbox
      label={words.mayCancel}
      description={words.mayCancelDescription}
      isSelected={settings.mayCancel}
      onChange={(mayCancel) => onChange({ ...settings, mayCancel })}
      {...errorAt(refusal, rules, "/candidates_may_cancel")}
    />
  );
}

/**
 * When candidates who see the solutions, and their result as they end, see
 * the solutions with the explanation of each question: from the close, or
 * with their result, from where they may tell the others. Who may have the
 * results released then chooses, and only in a draft; `fixedBy` gives why it
 * is fixed otherwise.
 */
export function SolutionsField({
  settings,
  rules,
  refusal,
  onChange,
  fixedBy,
}: FieldsProps & { readonly fixedBy: string | undefined }): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  if (settings.released === "by_staff") {
    return null;
  }
  if (fixedBy !== undefined) {
    return (
      <Fixed label={words.solutionsShown} reason={fixedBy}>
        <p>{words.solutionsWhen[settings.solutions]}</p>
      </Fixed>
    );
  }
  return (
    <>
      <RadioGroup<SolutionsShown>
        label={words.solutionsShown}
        options={(["at_close", "at_completion"] as const).map((solutions) => ({
          value: solutions,
          label: words.solutionsWhen[solutions],
        }))}
        value={settings.solutions}
        onChange={(solutions) => onChange({ ...settings, solutions })}
        {...errorAt(refusal, rules, "/solutions_shown")}
      />
      {settings.solutions === "at_completion" ? (
        <Notice>{words.solutionsTold}</Notice>
      ) : null}
    </>
  );
}

/**
 * Whether each final result released is issued as a score report, where
 * candidates read something of their results; who may release results
 * turns it on or off, and `fixedBy` gives why it is fixed otherwise.
 */
export function ReportsField({
  settings,
  rules,
  refusal,
  onChange,
  fixedBy,
}: FieldsProps & { readonly fixedBy: string | undefined }): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  if (settings.reads === "nothing") {
    return null;
  }
  if (fixedBy !== undefined) {
    return (
      <Fixed label={words.scoreReports} reason={fixedBy}>
        <p>{settings.scoreReports ? words.reportsOn : words.reportsOff}</p>
      </Fixed>
    );
  }
  return (
    <Checkbox
      label={words.reportsIssued}
      description={words.reportsDescription}
      isSelected={settings.scoreReports}
      onChange={(scoreReports) => onChange({ ...settings, scoreReports })}
      {...errorAt(refusal, rules, "/score_reports")}
    />
  );
}

/**
 * Whether candidates read the comments of their markers, where they read
 * something of their results. It changes in any state, since a comment
 * written before it is ticked never comes with a result.
 */
export function CommentsField({
  settings,
  rules,
  refusal,
  onChange,
}: FieldsProps): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  return settings.reads === "nothing" ? null : (
    <Checkbox
      label={words.commentsShown}
      description={words.commentsDescription}
      isSelected={settings.commentsShown}
      onChange={(commentsShown) => onChange({ ...settings, commentsShown })}
      {...errorAt(refusal, rules, "/marker_comments_shown")}
    />
  );
}

/**
 * The score board of the examination `id`, beside its address, once it is
 * created, and what it discloses (`specs/platform/staff-interface/examinations`
 * "Settings of an examination by when they act"). It is turned on in a draft
 * alone, and on or off by who may release results; a board needs results
 * candidates read as they end, of which the group says so where they are not.
 */
export function ScoreBoardField({
  settings,
  rules,
  refusal,
  onChange,
  id,
  state,
  scopes,
}: FieldsProps & {
  /** The examination, once it is created. */
  readonly id: string | undefined;
  readonly state: ExaminationState;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const strings = useStrings();
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.examinations;
  const possible =
    settings.released === "at_completion" && settings.reads !== "nothing";
  const switched = scopes.includes("results:release")
    ? state === "draft" || settings.scoreBoard
      ? undefined
      : words.boardBeforePublication
    : areaStrings.examinations.releasedByReleasers;
  return (
    <SettingsGroup title={words.scoreBoard}>
      {!possible && !settings.scoreBoard ? (
        <p>{words.boardNeeds}</p>
      ) : (
        <>
          {id === undefined ? null : (
            <CopyField
              label={words.boardAddress}
              value={
                new URL(`/candidate/board.html#${id}`, location.origin).href
              }
              copyLabel={strings.handover.copyLink}
              copiedText={strings.handover.copied}
              notCopiedText={strings.handover.notCopied}
            />
          )}
          {switched === undefined ? (
            <Checkbox
              label={words.boardShown}
              description={words.boardWarning}
              isSelected={settings.scoreBoard}
              onChange={(scoreBoard) => onChange({ ...settings, scoreBoard })}
              {...errorAt(refusal, rules, "/score_board")}
            />
          ) : (
            <Fixed reason={switched}>
              <p>{settings.scoreBoard ? words.boardOn : words.boardOff}</p>
            </Fixed>
          )}
        </>
      )}
    </SettingsGroup>
  );
}
