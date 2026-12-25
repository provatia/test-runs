/** What is asked of the fields of the settings. */

import type { RoomHours } from "@provatia/platform-client";

import type { FieldRules } from "../../../api/refusal.tsx";
import { contextRules } from "../../../forms/attempt-context.tsx";
import type { Strings } from "../../../locales/locale.ts";
import type { ExaminationsStrings } from "../../../locales/part-strings.ts";
import type { Settings } from "./settings.ts";

/**
 * The rule of each field of `settings`, by the pointer the API names it, and
 * of the hours of each of `rooms`, which the window holds.
 */
export function settingsRules(
  settings: Settings,
  strings: Strings,
  areaStrings: ExaminationsStrings,
  rooms: readonly RoomHours[] = [],
): FieldRules {
  const { rankRules, roomOutside, scheduleRules } = areaStrings.examinations;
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
    ...Object.fromEntries(
      rooms.flatMap(({ room }, index) =>
        ["opens_at", "closes_at"].map((time) => [
          `/room_hours/${String(index)}/${time}`,
          roomOutside(room),
        ]),
      ),
    ),
  };
}
