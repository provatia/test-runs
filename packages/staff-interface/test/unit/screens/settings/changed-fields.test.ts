/** What the audit trail says of each field that a change gave another value. */
import { expect, test } from "vitest";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ENGLISH as SETTINGS } from "../../../../src/locales/settings/english.ts";
import {
  fieldsOf,
  saidChanges,
} from "../../../../src/screens/settings/changed-fields.ts";
import { shownTime, shownWindow } from "../../../../src/time/shown.ts";

import PLATFORM from "../../../../../../docs/platform-api/openapi.json" with { type: "json" };

const { roleNames } = ENGLISH;

test("every member that a change of an examination or of the organisation takes has a name", () => {
  const { UpdateExamination, UpdateOrganization } = PLATFORM.components.schemas;
  const taken = [UpdateExamination, UpdateOrganization];
  expect(Object.keys(fieldsOf(EXAMINATIONS, SETTINGS, roleNames))).toEqual(
    expect.arrayContaining(
      taken.flatMap(({ properties }) => Object.keys(properties)),
    ),
  );
});

/**
 * platform/staff-interface/settings#End moved by a colleague
 * platform/staff-interface/settings#Room removed by a colleague
 * platform/staff-interface/settings#More time given by a colleague
 */
test("a time, a number, and a choice are said before and after, and a text by its name alone", () => {
  const [ten, later] = ["2027-01-11T03:00:00Z", "2027-01-11T03:30:00Z"];
  const said = saidChanges(
    [
      { field: "/ends_at", before: ten, after: later },
      { field: "/title" },
      { field: "/context_values/COHORT" },
      { field: "/test", before: "tst_1", after: "tst_2" },
      { field: "/start_code_minutes", before: 30 },
      {
        field: "/results_released",
        before: "by_staff",
        after: "at_completion",
      },
      { field: "/safe_exam_browser", before: false, after: true },
      { field: "/rooms/0", before: { opens_at: ten, closes_at: later } },
      { field: "/rooms/2", after: {} },
      { field: "/rooms/1/closes_at", after: later },
      { field: "/rooms/1/name" },
      { field: "/offered_needs" },
      { field: "/offered_supports" },
      { field: "/additional_seconds/P1", after: 3600 },
      { field: "/additional_seconds/assembled-rot_01", after: 3600 },
      { field: "/outcomes/SKD" },
      { field: "/qti_identifier", before: "mars" },
      { field: "/a_later_one", before: 1, after: 2 },
    ],
    EXAMINATIONS,
    SETTINGS,
    roleNames,
    "en",
  );
  expect([...said]).toEqual([
    `Everyone stops at: ${shownTime(later, "en")}, instead of ${shownTime(ten, "en")}`,
    "Title",
    "What the questions read (COHORT)",
    "Test",
    "Minutes after which the start code changes: none, instead of 30",
    "Candidates see their result: As soon as they end, instead of Once you release it, after the close",
    "Taken in Safe Exam Browser: Yes, instead of No",
    `Rooms, room 1: removed, ${shownWindow(ten, later, "en")}`,
    "Rooms, room 3: new, no times of its own",
    `Nobody starts after, room 2: ${shownTime(later, "en")}, instead of none`,
    "Name of the room, room 2",
    "Every candidate may turn on",
    "Additional time in P1: 1 hour, instead of none",
    "Additional time in the whole test: 1 hour, instead of none",
    "SKD",
    "QTI identifier: none, instead of mars",
    "/a_later_one: 2, instead of 1",
  ]);
});

/** platform/staff-interface/settings#Administrator for an hour */
test("the roles of a staff member and the days of a retention are said before and after", () => {
  const said = saidChanges(
    [
      {
        field: "/roles",
        before: ["invigilator"],
        after: ["administrator", "invigilator"],
      },
      { field: "/assignments" },
      { field: "/display_name" },
      { field: "/examination_retention_days", before: 3650, after: 30 },
      { field: "/photo_retention_days", after: 365 },
    ],
    EXAMINATIONS,
    SETTINGS,
    roleNames,
    "en",
  );
  expect([...said]).toEqual([
    "What they do: Administrator and Invigilator, instead of Invigilator",
    "Examinations and rooms",
    "Name",
    "Days a closed examination is kept: 30, instead of 3,650",
    "Days each photo is held: 365, instead of none",
  ]);
});
