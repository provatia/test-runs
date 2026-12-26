/** What candidates are shown while they answer. */
import type { Test } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { errorAt } from "../../../api/refusal.tsx";
import { Checkbox, TextField } from "../../../components/index.ts";
import {
  OtherNeedsNote,
  SupportFields,
} from "../../../forms/access-needs/fields.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { type FieldsProps, SettingsGroup } from "./group.tsx";
import { isEndless } from "./settings.ts";
import { ScheduleField } from "./times.tsx";

/** The pointer of the supports offered in a request. */
export const OFFERED_NEEDS = "/offered_needs";

/**
 * What the question screen does, which acts on a candidate after their
 * admission: whether the end waits for every answer, whether the first
 * option confirmed is final, and the minutes left when a candidate is
 * warned, which a draft alone changes, as its delivery is created with them;
 * the supports every candidate may turn on, which reach the attempts
 * started after a change until the close; and when each part of `test` opens
 * and closes, which a schedule that is kept cannot be without.
 */
export function QuestionScreenFields({
  settings,
  rules,
  refusal,
  onChange,
  isDraft,
  isScheduleKept,
  test,
}: FieldsProps & {
  readonly isDraft: boolean;
  readonly isScheduleKept: boolean;
  readonly test: Test | undefined;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  return (
    <SettingsGroup title={words.questionScreen}>
      {!isDraft ? null : (
        <>
          <Checkbox
            label={words.endWaits}
            description={words.endWaitsDescription(isEndless(settings, test))}
            isSelected={settings.endWaits}
            onChange={(endWaits) => onChange({ ...settings, endWaits })}
            {...errorAt(refusal, rules, "/end_waits_for_answers")}
          />
          <Checkbox
            label={words.finalWhenChosen}
            description={words.finalWhenChosenDescription}
            isSelected={settings.finalWhenChosen}
            onChange={(finalWhenChosen) => {
              onChange({ ...settings, finalWhenChosen });
            }}
            {...errorAt(refusal, rules, "/answers_final_when_chosen")}
          />
          <TextField
            label={words.warningMinutes}
            description={words.warningMinutesDescription}
            name="time_warning_minutes"
            inputMode="numeric"
            autoComplete="off"
            isRequired
            value={settings.warningMinutes}
            onChange={(warningMinutes) => {
              onChange({ ...settings, warningMinutes });
            }}
            {...errorAt(refusal, rules, "/time_warning_minutes")}
          />
        </>
      )}
      <fieldset className="staff-group">
        <legend>{words.offeredSupports}</legend>
        <p>{words.offeredSupportsDescription}</p>
        <SupportFields
          value={settings.supports}
          refusal={refusal}
          pointer={OFFERED_NEEDS}
          onChange={(supports) => onChange({ ...settings, supports })}
        />
        <OtherNeedsNote stated={settings.otherSupports} prohibited={[]} />
      </fieldset>
      <ScheduleField
        settings={settings}
        rules={rules}
        refusal={refusal}
        onChange={onChange}
        parts={test?.parts ?? []}
        isKept={isScheduleKept}
      />
    </SettingsGroup>
  );
}
