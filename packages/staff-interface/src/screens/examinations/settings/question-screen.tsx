/** What candidates are shown while they answer. */
import type { ExaminationState, SupportNeed } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { errorAt } from "../../../api/refusal.tsx";
import { Checkbox, TextField } from "../../../components/index.ts";
import {
  OtherNeedsNote,
  SupportFields,
} from "../../../forms/access-needs/fields.tsx";
import { saidSupports } from "../../../forms/access-needs/needs.ts";
import { accessNeedsStrings } from "../../../locales/access-needs/strings.ts";
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { type FieldsProps, Fixed, SettingsGroup } from "./group.tsx";
import { type OutlinedPart, ScheduleField } from "./times.tsx";

/** The pointer of the supports offered in a request. */
export const OFFERED_NEEDS = "/offered_needs";

/**
 * What the question screen does, which acts on a candidate after their
 * admission: whether the end waits for every answer, whether the first
 * option confirmed is final, and the minutes left when a candidate is
 * warned, which a draft alone changes, as its delivery is created with them;
 * the supports every candidate may turn on, which reach the attempts
 * started after a change until the close; and, where the test's `parts` are
 * given, when each opens and closes.
 */
export function QuestionScreenFields({
  settings,
  rules,
  refusal,
  onChange,
  state = "draft",
  offered = [],
  parts,
}: FieldsProps & {
  readonly state?: ExaminationState;
  /** The supports a closed examination offers. */
  readonly offered?: readonly SupportNeed[];
  readonly parts?: readonly OutlinedPart[];
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const needs = accessNeedsStrings.useStrings();
  const language = useLanguage();
  return (
    <SettingsGroup title={words.questionScreen}>
      {state !== "draft" ? (
        <Fixed reason={words.publishedFixed}>
          <p>{settings.endWaits ? words.endWaitsFixed : words.endFreeFixed}</p>
          {settings.finalWhenChosen ? (
            <p>{words.finalWhenChosenFixed}</p>
          ) : null}
          <p>{words.warningMinutesFixed(Number(settings.warningMinutes))}</p>
        </Fixed>
      ) : (
        <>
          <Checkbox
            label={words.endWaits}
            description={words.endWaitsDescription}
            isSelected={settings.endWaits}
            onChange={(endWaits) => {
              onChange({ ...settings, endWaits });
            }}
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
      {state === "closed" ? (
        <Fixed reason={words.closedFixed}>
          <p>
            {offered.length === 0
              ? words.noSupportsFixed
              : words.supportsFixed(saidSupports(offered, needs, language))}
          </p>
        </Fixed>
      ) : (
        <fieldset className="staff-group">
          <legend>{words.offeredSupports}</legend>
          <p>{words.offeredSupportsDescription}</p>
          <SupportFields
            value={settings.supports}
            refusal={refusal}
            pointer={OFFERED_NEEDS}
            onChange={(supports) => {
              onChange({ ...settings, supports });
            }}
          />
          <OtherNeedsNote stated={settings.otherSupports} prohibited={[]} />
        </fieldset>
      )}
      {parts === undefined ? null : (
        <ScheduleField
          settings={settings}
          rules={rules}
          refusal={refusal}
          onChange={onChange}
          parts={parts}
        />
      )}
    </SettingsGroup>
  );
}
