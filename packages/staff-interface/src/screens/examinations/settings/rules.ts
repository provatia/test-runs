/** What is asked of the fields of the settings. */

import type { ExaminationRoom } from "@provatia/platform-client";

import type { FieldRules } from "../../../api/refusal.tsx";
import type { ExaminationsStrings } from "../../../locales/part-strings.ts";
import type { Settings } from "./settings.ts";

/**
 * The rule of each field of `settings`, by the pointer the API names it, and
 * of the hours of each of `rooms`, which the window holds.
 */
export function settingsRules(
  settings: Settings,
  areaStrings: ExaminationsStrings,
  rooms: readonly ExaminationRoom[] = [],
): FieldRules {
  const { rankRules, roomOutside, scheduleRules } = areaStrings.examinations;
  return {
    ...areaStrings.examinations.rules,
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
    ...Object.fromEntries(
      rooms.flatMap(({ name }, index) =>
        ["opens_at", "closes_at"].map((time) => [
          `/rooms/${String(index)}/${time}`,
          roomOutside(name),
        ]),
      ),
    ),
  };
}
