import type { Examination } from "@provatia/platform-client";
import { expect, test } from "vitest";

import {
  contextOf,
  NO_CONTEXT,
} from "../../../../../src/forms/attempt-context.tsx";
import {
  changeOf,
  creationOf,
  likenessOf,
  NEW_SETTINGS,
  settingsOf,
} from "../../../../../src/screens/examinations/settings/settings.ts";
import { DRAFT } from "../support.ts";

/** Context variables, the last of which no field can show. */
const VALUES: Readonly<Record<string, object>> = {
  cohort: { base: { string: "north" } },
  room: { base: { integer: 4 } },
  seats: { list: { integer: [1, 2] } },
};

/** A draft with a common end and context variables, as the API returns one. */
const EXAMINATION: Examination = {
  ...DRAFT,
  ends_at: "2027-01-11T12:00:00Z",
  // The API's description gives a value no shape.
  context_values: VALUES as Required<Examination>["context_values"],
};

test("settings as they are held change nothing", () => {
  expect(changeOf(settingsOf(EXAMINATION), EXAMINATION)).toEqual({});
});

test("a change carries what differs alone, and removes what was emptied with null", () => {
  const settings = {
    ...settingsOf(EXAMINATION),
    title: "Mars again",
    endsAt: "",
    attemptLimit: "2",
    context: contextOf(null, { cohort: { base: { string: "south" } } }),
  };
  expect(changeOf(settings, EXAMINATION)).toEqual({
    title: "Mars again",
    ends_at: null,
    attempt_limit: 2,
    context_values: { room: null, cohort: { base: { string: "south" } } },
  });
});

test("a rank is sent whole once it changes, removed with null, and never read where candidates read nothing", () => {
  const ranked = {
    ...EXAMINATION,
    rank: { outcomes: ["SCORE", "TKP"], shown_to_candidates: true },
  };
  const held = settingsOf(ranked);
  expect(changeOf(held, ranked)).toEqual({});
  expect(changeOf({ ...held, rankedBy: ["TKP", "SCORE"] }, ranked)).toEqual({
    rank: { outcomes: ["TKP", "SCORE"], shown_to_candidates: true },
  });
  expect(changeOf({ ...held, rankedBy: [] }, ranked)).toEqual({
    rank: null,
  });
  expect(
    creationOf({
      ...NEW_SETTINGS,
      reads: "nothing",
      rankedBy: ["SCORE"],
      rankShown: true,
    }),
  ).toMatchObject({
    rank: { outcomes: ["SCORE"], shown_to_candidates: false },
  });
  expect(creationOf(NEW_SETTINGS)).not.toHaveProperty("rank");
});

test("a cut entered is sent with its numbers, and a number entered otherwise as it is, for the API to refuse", () => {
  const entered = {
    ...NEW_SETTINGS,
    rankedBy: ["SCORE"],
    rankCut: {
      places: " 120 ",
      multiple: "1,5",
      label: "3 × kebutuhan",
      eligible: "LULUS_PG",
    },
  };
  expect(creationOf(entered)).toMatchObject({
    rank: {
      outcomes: ["SCORE"],
      shown_to_candidates: false,
      cut: {
        places: 120,
        multiple: 1.5,
        label: "3 × kebutuhan",
        eligible: "LULUS_PG",
      },
    },
  });
  expect(
    creationOf({
      ...entered,
      rankCut: { places: "many", multiple: "3", label: "", eligible: "" },
    }),
  ).toMatchObject({
    rank: { cut: { places: "many", multiple: 3, label: "" } },
  });
});

test("a cut is kept when the rank's outcomes change, and removed with the rank's cut alone", () => {
  const cut = { places: 120, multiple: 3, label: "3 × kebutuhan" };
  const ranked = {
    ...EXAMINATION,
    rank: { outcomes: ["SCORE"], shown_to_candidates: true, cut },
  };
  const held = settingsOf(ranked);
  expect(changeOf(held, ranked)).toEqual({});
  expect(changeOf({ ...held, rankedBy: ["SCORE", "TKP"] }, ranked)).toEqual({
    rank: { outcomes: ["SCORE", "TKP"], shown_to_candidates: true, cut },
  });
  expect(changeOf({ ...held, rankCut: undefined }, ranked)).toEqual({
    rank: { outcomes: ["SCORE"], shown_to_candidates: true },
  });
});

test("the time of the solutions is sent only where candidates read them", () => {
  const solutions = {
    ...EXAMINATION,
    candidates_read: "score_responses_and_solutions",
    solutions_shown: "at_close",
  } satisfies Examination;
  const held = settingsOf(solutions);
  expect(changeOf(held, solutions)).toEqual({});
  expect(changeOf({ ...held, solutions: "at_completion" }, solutions)).toEqual({
    solutions_shown: "at_completion",
  });
  expect(
    changeOf(
      { ...held, reads: "score", solutions: "at_completion" },
      solutions,
    ),
  ).toEqual({ candidates_read: "score" });
  expect(
    creationOf({
      ...NEW_SETTINGS,
      reads: "score_responses_and_solutions",
      solutions: "at_completion",
    }),
  ).toMatchObject({ solutions_shown: "at_completion" });
  expect(
    creationOf({ ...NEW_SETTINGS, reads: "score", solutions: "at_completion" }),
  ).not.toHaveProperty("solutions_shown");
});

test("cancelling is offered where candidates read their result, and withdrawn with what they read", () => {
  const offering = { ...settingsOf(EXAMINATION), mayCancel: true };
  expect(changeOf(offering, EXAMINATION)).toEqual({
    candidates_may_cancel: true,
  });
  expect(creationOf({ ...NEW_SETTINGS, mayCancel: true })).toMatchObject({
    candidates_may_cancel: true,
  });
  expect(
    creationOf({ ...NEW_SETTINGS, reads: "nothing", mayCancel: true }),
  ).toMatchObject({ candidates_may_cancel: false });
  const offered = { ...EXAMINATION, candidates_may_cancel: true };
  expect(
    changeOf({ ...settingsOf(offered), reads: "nothing" }, offered),
  ).toEqual({ candidates_read: "nothing", candidates_may_cancel: false });
});

test("results are issued as score reports where candidates read something of them, and no longer once they read nothing", () => {
  const issuing = { ...settingsOf(EXAMINATION), scoreReports: true };
  expect(changeOf(issuing, EXAMINATION)).toEqual({ score_reports: true });
  expect(creationOf({ ...NEW_SETTINGS, scoreReports: true })).toMatchObject({
    score_reports: true,
  });
  expect(
    creationOf({ ...NEW_SETTINGS, reads: "nothing", scoreReports: true }),
  ).toMatchObject({ score_reports: false });
  const issued = { ...EXAMINATION, score_reports: true };
  expect(settingsOf(issued).scoreReports).toBe(true);
  expect(changeOf({ ...settingsOf(issued), reads: "nothing" }, issued)).toEqual(
    { candidates_read: "nothing", score_reports: false },
  );
});

test("candidates read the marker's comment where they read something of their results, and no longer once they read nothing", () => {
  const showing = { ...settingsOf(EXAMINATION), commentsShown: true };
  expect(changeOf(showing, EXAMINATION)).toEqual({
    marker_comments_shown: true,
  });
  expect(creationOf({ ...NEW_SETTINGS, commentsShown: true })).toMatchObject({
    marker_comments_shown: true,
  });
  expect(
    creationOf({ ...NEW_SETTINGS, reads: "nothing", commentsShown: true }),
  ).toMatchObject({ marker_comments_shown: false });
  const shown = { ...EXAMINATION, marker_comments_shown: true };
  expect(changeOf({ ...settingsOf(shown), reads: "nothing" }, shown)).toEqual({
    candidates_read: "nothing",
    marker_comments_shown: false,
  });
  expect(likenessOf(shown, ["examinations:write"]).commentsShown).toBe(true);
});

test("a value no field can show is named, and left as it is where the others go", () => {
  const held = settingsOf(EXAMINATION);
  expect(held.context.others).toEqual(["seats"]);
  expect(changeOf({ ...held, context: NO_CONTEXT }, EXAMINATION)).toEqual({
    context_values: { cohort: null, room: null },
  });
});

test("a creation states each setting, and leaves out what is missing for the API to ask for", () => {
  expect(
    creationOf({ ...NEW_SETTINGS, title: "Mars", attemptLimit: "x" }),
  ).toEqual({
    title: "Mars",
    attempt_limit: "x",
    candidates_read: "score",
    admitted_by: "invigilator",
    device_check: "none",
    end_waits_for_answers: false,
    answers_final_when_chosen: false,
    time_warning_minutes: 5,
    offered_needs: [],
    results_released: "by_staff",
    candidates_may_cancel: false,
    score_board: false,
    safe_exam_browser: false,
    score_reports: false,
    marker_comments_shown: false,
    marking: { markers: 1 },
    context_values: {},
  });
});

test("marking by two markers is created with its tolerance, in either language's decimals, and its resolution", () => {
  const marking = { markers: 2, tolerance: "0,5", resolution: "mean" } as const;
  expect(creationOf({ ...NEW_SETTINGS, marking })).toMatchObject({
    marking: { markers: 2, tolerance: 0.5, resolution: "mean" },
  });
});

test("what is left out of the marking by two markers is left out of the request", () => {
  const marking = { markers: 2, tolerance: " ", resolution: "" } as const;
  expect(creationOf({ ...NEW_SETTINGS, marking })).toMatchObject({
    marking: { markers: 2 },
  });
});

test("a change of the marking carries what differs alone", () => {
  const held: Examination = {
    ...EXAMINATION,
    marking: { markers: 2, tolerance: 1, resolution: "higher" },
  };
  const settings = settingsOf(held);
  expect(changeOf(settings, held)).toEqual({});
  expect(
    changeOf(
      { ...settings, marking: { ...settings.marking, tolerance: "2" } },
      held,
    ),
  ).toEqual({ marking: { tolerance: 2 } });
  expect(
    changeOf(
      { ...settings, marking: { ...settings.marking, resolution: "lower" } },
      held,
    ),
  ).toEqual({ marking: { resolution: "lower" } });
});

test("a change to one marker removes what goes with two", () => {
  const held: Examination = {
    ...EXAMINATION,
    marking: { markers: 2, tolerance: 1, resolution: "higher" },
  };
  const settings = settingsOf(held);
  expect(
    changeOf(
      { ...settings, marking: { ...settings.marking, markers: 1 } },
      held,
    ),
  ).toEqual({ marking: { markers: 1, tolerance: null, resolution: null } });
});

/** platform/staff-interface/examinations#Support offered through the API */
test("the supports offered to every candidate are sent as access needs once they change, and an examination like it takes its document along", () => {
  const document = "<access-for-all-pnp/>";
  const size = { support: "text-appearance", font_size: 24 } as const;
  const examination = {
    ...EXAMINATION,
    offered_supports: document,
    offered_needs: [{ support: "line-reader" }, size],
    other_offered: ["calculator-on-screen"],
  } as const;
  const settings = settingsOf(examination);
  expect(settings.otherSupports).toEqual(["calculator-on-screen"]);
  expect(changeOf(settings, examination)).toEqual({});
  const { "line-reader": reader, ...supports } = settings.supports;
  expect(reader).toEqual({ isActive: false, setting: "" });
  expect(changeOf({ ...settings, supports }, examination)).toEqual({
    offered_needs: [size],
  });
  expect(creationOf(settings)).toMatchObject({
    offered_supports: document,
    offered_needs: [size, { support: "line-reader" }],
  });
});

/** platform/attempt-settings#Answers final when chosen */
test("answers final when chosen are read, created, and changed as the examination states them", () => {
  const final = { ...EXAMINATION, answers_final_when_chosen: true };
  expect(settingsOf(final).finalWhenChosen).toBe(true);
  expect(
    creationOf({ ...NEW_SETTINGS, title: "EPS-TOPIK", finalWhenChosen: true }),
  ).toMatchObject({ answers_final_when_chosen: true });
  expect(
    changeOf(
      { ...settingsOf(EXAMINATION), finalWhenChosen: true },
      EXAMINATION,
    ),
  ).toEqual({ answers_final_when_chosen: true });
});

/** platform/staff-interface/examinations#Limit stated */
test("a limit of breaks is read, created, changed, and removed as the examination states it", () => {
  const limited = { ...EXAMINATION, break_minutes: 10 };
  expect(settingsOf(limited).breakMinutes).toBe("10");
  expect(settingsOf(EXAMINATION).breakMinutes).toBe("");
  expect(
    creationOf({ ...NEW_SETTINGS, title: "UTBK", breakMinutes: " 10 " }),
  ).toMatchObject({ break_minutes: 10 });
  expect(creationOf({ ...NEW_SETTINGS, title: "UTBK" })).not.toHaveProperty(
    "break_minutes",
  );
  expect(
    changeOf({ ...settingsOf(EXAMINATION), breakMinutes: "10" }, EXAMINATION),
  ).toEqual({ break_minutes: 10 });
  expect(
    changeOf({ ...settingsOf(limited), breakMinutes: "" }, limited),
  ).toEqual({ break_minutes: null });
});

/** platform/attempt-settings#Subtests of SIMAK UI */
test("a schedule of test parts is read, created, moved, and removed as the examination states it", () => {
  const part_schedule = [
    {
      test_part: "math",
      opens_at: "2027-03-14T01:30:00Z",
      closes_at: "2027-03-14T02:25:00Z",
    },
    {
      test_part: "english",
      opens_at: "2027-03-14T02:25:00Z",
      closes_at: "2027-03-14T02:55:00Z",
    },
  ];
  const scheduled = { ...EXAMINATION, part_schedule };
  const held = settingsOf(scheduled);
  expect(held.schedule.map(({ testPart }) => testPart)).toEqual([
    "math",
    "english",
  ]);
  expect(settingsOf(EXAMINATION).schedule).toEqual([]);
  expect(creationOf({ ...held, title: "SIMAK UI" })).toMatchObject({
    part_schedule,
  });
  expect(creationOf({ ...NEW_SETTINGS, title: "UTBK" })).not.toHaveProperty(
    "part_schedule",
  );
  expect(changeOf(held, scheduled)).toEqual({});
  const moved = held.schedule.map((part) => ({
    ...part,
    opensAt: part.opensAt.replace("03-14", "03-15"),
    closesAt: part.closesAt.replace("03-14", "03-15"),
  }));
  expect(changeOf({ ...held, schedule: moved }, scheduled)).toEqual({
    part_schedule: [
      {
        test_part: "math",
        opens_at: "2027-03-15T01:30:00Z",
        closes_at: "2027-03-15T02:25:00Z",
      },
      {
        test_part: "english",
        opens_at: "2027-03-15T02:25:00Z",
        closes_at: "2027-03-15T02:55:00Z",
      },
    ],
  });
  expect(changeOf({ ...held, schedule: [] }, scheduled)).toEqual({
    part_schedule: null,
  });
});

test("linking items are sent as identifiers once they change, and a creation sends none unless entered", () => {
  const held = { ...EXAMINATION, linking_items: ["q3", "q4"] };
  const settings = settingsOf(held);
  expect(changeOf(settings, held)).toEqual({});
  expect(changeOf({ ...settings, linkingItems: " q3,  q4 q5 " }, held)).toEqual(
    { linking_items: ["q3", "q4", "q5"] },
  );
  expect(changeOf({ ...settings, linkingItems: "" }, held)).toEqual({
    linking_items: [],
  });
  expect(creationOf(NEW_SETTINGS)).not.toHaveProperty("linking_items");
});

/** platform/staff-interface/examinations#Examination put off by a week */
test("the hours of a room move with an examination that is moved as a whole, and with no other change of its times", () => {
  const held: Examination = {
    ...EXAMINATION,
    opens_at: "2027-01-16T01:00:00Z",
    closes_at: "2027-01-16T10:00:00Z",
    room_hours: [
      {
        room: "Bandung 2",
        opens_at: "2027-01-16T06:00:00Z",
        closes_at: "2027-01-16T06:30:00Z",
      },
    ],
  };
  const settings = settingsOf(held);
  const opensAt = "2027-01-23T01:00:00.000Z";
  const closesAt = "2027-01-23T10:00:00.000Z";
  expect(changeOf({ ...settings, opensAt, closesAt }, held)).toEqual({
    opens_at: opensAt,
    closes_at: closesAt,
    room_hours: [
      {
        room: "Bandung 2",
        opens_at: "2027-01-23T06:00:00.000Z",
        closes_at: "2027-01-23T06:30:00.000Z",
      },
    ],
  });
  expect(changeOf({ ...settings, closesAt }, held)).toEqual({
    closes_at: closesAt,
  });
});
