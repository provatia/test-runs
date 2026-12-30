/** When the examination, and each part of its test, opens and closes. */
import type { Test } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { errorAt, RefusedGroup } from "../../../api/refusal.tsx";
import {
  Checkbox,
  DateTimeField,
  TextField,
} from "../../../components/index.ts";
import { useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { type FieldsProps, Fixed, useLast } from "./group.tsx";
import { type EnteredPart, isEndless, isUntimed } from "./settings.ts";

/** Fields whose words depend on whether the test has a time limit. */
type TimesProps = FieldsProps & { readonly test: Test | undefined };

/** When the examination opens, and closes to new attempts. */
export function WindowFields({
  settings,
  rules,
  refusal,
  onChange,
  test,
}: TimesProps): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  /** The error of the time `name`, or of a room's that it leaves out. */
  const errorOf = (name: string) =>
    Object.keys(rules)
      .filter(
        (pointer) =>
          pointer === `/${name}` ||
          (pointer.startsWith("/rooms/") && pointer.endsWith(name)),
      )
      .map((pointer) => errorAt(refusal, rules, pointer))
      .find(({ errorMessage }) => errorMessage !== undefined);
  return (
    <>
      <DateTimeField
        label={words.opensAt}
        partLabels={strings.time.parts}
        isRequired
        value={settings.opensAt}
        onChange={(opensAt) => onChange({ ...settings, opensAt })}
        {...errorOf("opens_at")}
      />
      <DateTimeField
        label={words.closesAt}
        partLabels={strings.time.parts}
        description={words.closesAtDescription(isUntimed(settings, test))}
        isRequired
        value={settings.closesAt}
        onChange={(closesAt) => onChange({ ...settings, closesAt })}
        {...errorOf("closes_at")}
      />
    </>
  );
}

/**
 * When every attempt still open ends, if the examination states it, and what
 * follows for its `test` where nothing else ends one.
 */
export function EndField({
  settings,
  rules,
  refusal,
  onChange,
  test,
}: TimesProps): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  return (
    <DateTimeField
      label={words.endsAt}
      partLabels={strings.time.parts}
      description={
        isEndless(settings, test) ? words.endless : words.endsAtDescription
      }
      value={settings.endsAt}
      onChange={(endsAt) => onChange({ ...settings, endsAt })}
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
}: FieldsProps): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const { breakMinutes } = settings;
  const consequence =
    breakMinutes.trim() === ""
      ? words.breaksUnlimited
      : words.breaksLimited(breakMinutes.trim());
  return (
    <TextField
      label={words.breakMinutes}
      description={`${words.breaksOfWhom} ${consequence}`}
      name="break_minutes"
      inputMode="numeric"
      autoComplete="off"
      value={breakMinutes}
      onChange={(entered) => onChange({ ...settings, breakMinutes: entered })}
      {...errorAt(refusal, rules, "/break_minutes")}
    />
  );
}

/**
 * When each test part of the test opens and closes, if each has its own
 * times: one row of the part's title, its opening, and its closing, for
 * each part of the schedule, or of `parts` once it is turned on, which one
 * that `isKept` stays. A schedule changes until the first candidate starts,
 * which the API refuses after.
 */
export function ScheduleField({
  settings,
  rules,
  refusal,
  onChange,
  parts,
  isKept,
}: FieldsProps & {
  readonly parts: Test["parts"];
  readonly isKept: boolean;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const { schedule } = settings;
  const last = useLast(schedule.length === 0 ? undefined : schedule) ?? [];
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
      {isKept ? (
        <Fixed reason={words.scheduledDescription}>
          <p>{words.scheduled}.</p>
        </Fixed>
      ) : (
        <Checkbox
          label={words.scheduled}
          description={
            settings.test === ""
              ? `${words.needsTest} ${words.scheduledDescription}`
              : words.scheduledDescription
          }
          isSelected={schedule.length > 0}
          isDisabled={schedule.length === 0 && parts.length === 0}
          onChange={(isScheduled) => {
            onChange({
              ...settings,
              schedule: isScheduled
                ? parts.map(
                    ({ identifier }) =>
                      last.find(({ testPart }) => testPart === identifier) ?? {
                        testPart: identifier,
                        opensAt: "",
                        closesAt: "",
                      },
                  )
                : [],
            });
          }}
          {...errorAt(refusal, rules, "/part_schedule")}
        />
      )}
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
              value={opensAt}
              onChange={(time) => change(index, { opensAt: time })}
              {...errorAt(refusal, rules, `${at}/opens_at`)}
            />
            <DateTimeField
              label={words.partClosesAt}
              partLabels={strings.time.parts}
              isRequired
              value={closesAt}
              onChange={(time) => change(index, { closesAt: time })}
              {...errorAt(refusal, rules, `${at}/closes_at`)}
            />
          </fieldset>
        );
      })}
    </>
  );
}
