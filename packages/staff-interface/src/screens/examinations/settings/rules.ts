/** What is asked of the fields of the settings. */

import type { FieldRules } from "../../../api/refusal.tsx";
import {
  contextFaults,
  contextRules,
} from "../../../forms/attempt-context.tsx";
import type { ExaminationsStrings } from "../../../locales/examinations/strings.ts";
import type { Strings } from "../../../locales/locale.ts";
import type { Settings } from "./settings.ts";

/** The rule of each field of `settings`, by the pointer the API names it. */
export function settingsRules(
  settings: Settings,
  strings: Strings,
  areaStrings: ExaminationsStrings,
): FieldRules {
  const { rankRules, scheduleRules } = areaStrings.examinations;
  return {
    ...areaStrings.examinations.rules,
    ...contextRules(settings.context, strings),
    ...Object.fromEntries(
      settings.rankedBy.map((_, index) => [
        `/rank/outcomes/${String(index)}`,
        rankRules.outcome,
      ]),
    ),
    "/rank/cut/places": rankRules.places,
    "/rank/cut/multiple": rankRules.multiple,
    "/rank/cut/label": rankRules.label,
    "/rank/cut/eligible": rankRules.eligible,
    ...Object.fromEntries(
      settings.schedule.flatMap((_, index) => [
        [`/part_schedule/${String(index)}/test_part`, scheduleRules.testPart],
        [`/part_schedule/${String(index)}/opens_at`, scheduleRules.opensAt],
        [`/part_schedule/${String(index)}/closes_at`, scheduleRules.closesAt],
      ]),
    ),
  };
}

/**
 * The pointers of what `settings` hold that a request cannot carry: a time
 * half entered, which would be taken for none, and a context variable
 * without a name of its own.
 */
export function faultsOf(settings: Settings): readonly string[] {
  return [
    ...(settings.endsAt === null ? ["/ends_at"] : []),
    ...settings.schedule.flatMap(({ opensAt, closesAt }, index) =>
      (
        [
          ["opens_at", opensAt],
          ["closes_at", closesAt],
        ] as const
      )
        .filter(([, time]) => time === null)
        .map(([name]) => `/part_schedule/${String(index)}/${name}`),
    ),
    ...contextFaults(settings.context),
  ];
}
