/** When the examination, and each part of its test, opens and closes. */
import type { Test } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { errorAt, RefusedGroup } from "../../../api/refusal.tsx";
import {
  Checkbox,
  DateTimeField,
  TextField,
} from "../../../components/index.ts";
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { useStrings } from "../../../locales/localization.tsx";
import { type FieldsProps, Fixed } from "./group.tsx";
import type { EnteredPart } from "./settings.ts";

/** When the examination opens, and closes to new attempts. */
export function WindowFields({
  settings,
  rules,
  refusal,
  onChange,
}: FieldsProps): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  return (
    <>
      <DateTimeField
        label={words.opensAt}
        partLabels={strings.time.parts}
        isRequired
        {...(typeof settings.opensAt === "string"
          ? { defaultValue: settings.opensAt }
          : {})}
        onChange={(opensAt) => {
          onChange({ ...settings, opensAt });
        }}
        {...errorAt(refusal, rules, "/opens_at")}
      />
      <DateTimeField
        label={words.closesAt}
        partLabels={strings.time.parts}
        description={words.closesAtDescription}
        isRequired
        {...(typeof settings.closesAt === "string"
          ? { defaultValue: settings.closesAt }
          : {})}
        onChange={(closesAt) => {
          onChange({ ...settings, closesAt });
        }}
        {...errorAt(refusal, rules, "/closes_at")}
      />
    </>
  );
}

/** When every attempt still open ends, if the examination states it. */
export function EndField({
  settings,
  rules,
  refusal,
  onChange,
}: FieldsProps): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  return (
    <DateTimeField
      label={words.endsAt}
      partLabels={strings.time.parts}
      description={words.endsAtDescription}
      {...(typeof settings.endsAt === "string"
        ? { defaultValue: settings.endsAt }
        : {})}
      onChange={(endsAt) => {
        onChange({ ...settings, endsAt });
      }}
      {...errorAt(refusal, rules, "/ends_at")}
    />
  );
}

/**
 * How long the breaks of one candidate may take together, with what follows
 * for the room and the candidate: that a candidate may be out of sight, or
 * that the test goes on without them.
 */
export function BreaksField({
  settings,
  rules,
  refusal,
  onChange,
  isFixed,
}: FieldsProps & { readonly isFixed: boolean }): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const { breakMinutes } = settings;
  const consequence =
    breakMinutes.trim() === ""
      ? words.breaksUnlimited
      : words.breaksLimited(breakMinutes.trim());
  return isFixed ? (
    <Fixed label={words.breakMinutes} reason={words.publishedFixed}>
      <p>{consequence}</p>
    </Fixed>
  ) : (
    <TextField
      label={words.breakMinutes}
      description={`${words.breaksOfWhom} ${consequence}`}
      name="break_minutes"
      inputMode="numeric"
      autoComplete="off"
      value={breakMinutes}
      onChange={(entered) => {
        onChange({ ...settings, breakMinutes: entered });
      }}
      {...errorAt(refusal, rules, "/break_minutes")}
    />
  );
}

/** A test part as the outline of a test gives it. */
export type OutlinedPart = Test["parts"][number];

/**
 * When each test part of the test opens and closes, if each has its own
 * times: one row of the part's title, its opening, and its closing, for
 * each part of the schedule, or of `parts` once it is turned on. A
 * schedule changes until the first candidate starts, which the API
 * refuses after.
 */
export function ScheduleField({
  settings,
  rules,
  refusal,
  onChange,
  parts,
}: FieldsProps & { readonly parts: readonly OutlinedPart[] }): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const { schedule } = settings;
  const titleOf = (testPart: string) =>
    parts.find(({ identifier }) => identifier === testPart)?.title ?? testPart;
  const change = (index: number, given: Partial<EnteredPart>) => {
    onChange({
      ...settings,
      schedule: schedule.map((part, at) =>
        at === index ? { ...part, ...given } : part,
      ),
    });
  };
  return (
    <>
      <Checkbox
        label={words.scheduled}
        description={words.scheduledDescription}
        isSelected={schedule.length > 0}
        isDisabled={schedule.length === 0 && parts.length === 0}
        onChange={(isScheduled) => {
          onChange({
            ...settings,
            schedule: isScheduled
              ? parts.map(({ identifier }) => ({
                  testPart: identifier,
                  opensAt: undefined,
                  closesAt: undefined,
                }))
              : [],
          });
        }}
        {...errorAt(refusal, rules, "/part_schedule")}
      />
      {schedule.map(({ testPart, opensAt, closesAt }, index) => {
        const at = `/part_schedule/${String(index)}`;
        const { errorMessage } = errorAt(refusal, rules, `${at}/test_part`);
        return (
          <fieldset
            key={`${testPart} ${String(index)}`}
            className="staff-group"
          >
            <legend>{titleOf(testPart)}</legend>
            {errorMessage === undefined ? null : (
              <RefusedGroup>{errorMessage}</RefusedGroup>
            )}
            <DateTimeField
              label={words.partOpensAt}
              partLabels={strings.time.parts}
              isRequired
              {...(typeof opensAt === "string"
                ? { defaultValue: opensAt }
                : {})}
              onChange={(time) => {
                change(index, { opensAt: time });
              }}
              {...errorAt(refusal, rules, `${at}/opens_at`)}
            />
            <DateTimeField
              label={words.partClosesAt}
              partLabels={strings.time.parts}
              isRequired
              {...(typeof closesAt === "string"
                ? { defaultValue: closesAt }
                : {})}
              onChange={(time) => {
                change(index, { closesAt: time });
              }}
              {...errorAt(refusal, rules, `${at}/closes_at`)}
            />
          </fieldset>
        );
      })}
    </>
  );
}
