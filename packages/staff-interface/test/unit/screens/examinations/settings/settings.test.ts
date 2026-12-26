import type { Examination, ExaminationInFull } from "@provatia/platform-client";
import { expect, test } from "vitest";

import {
  changeOf,
  creationOf,
  likenessOf,
  NEW_SETTINGS,
  type Settings,
  settingsOf,
  withFixed,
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
  };
  expect(changeOf(settings, EXAMINATION)).toEqual({
    title: "Mars again",
    ends_at: null,
    attempt_limit: 2,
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

/** platform/staff-interface/examinations#Solutions shown after all */
test("candidates who read their score read the solutions too without a time for these, which a publication fixes, being stated", () => {
  const held: Examination = {
    ...EXAMINATION,
    candidates_read: "score",
    solutions_shown: "at_close",
  };
  const reading = {
    ...settingsOf(held),
    reads: "score_responses_and_solutions",
  } satisfies Settings;
  expect(changeOf(reading, held)).toEqual({
    candidates_read: "score_responses_and_solutions",
  });
  expect(changeOf({ ...reading, solutions: "at_completion" }, held)).toEqual({
    candidates_read: "score_responses_and_solutions",
    solutions_shown: "at_completion",
  });
});

/** platform/staff-interface/examinations#Published while its settings are changed */
test("a change of every setting leaves out what the publication, the close, and the first release have fixed", () => {
  const held = {
    ...DRAFT,
    candidates_read: "score",
    safe_exam_browser: true,
    solutions_shown: "at_close",
  } satisfies ExaminationInFull;
  const every: Settings = {
    title: "Mars again",
    test: "tst_2",
    version: 2,
    opensAt: "2027-01-12T08:00:00Z",
    closesAt: "2027-01-12T11:00:00Z",
    endsAt: "2027-01-12T12:00:00Z",
    attemptLimit: "2",
    reads: "score_responses_and_solutions",
    admittedBy: "invigilator",
    deviceCheck: "sound",
    endWaits: true,
    finalWhenChosen: true,
    warningMinutes: "10",
    startCodeMinutes: "5",
    breakMinutes: "15",
    schedule: [{ testPart: "math", opensAt: "", closesAt: "" }],
    supports: { captions: { isActive: false, setting: "" } },
    supportsDocument: null,
    otherSupports: [],
    released: "by_staff",
    solutions: "at_completion",
    mayCancel: true,
    rankedBy: ["SCORE"],
    rankShown: true,
    rankCut: undefined,
    scoreBoard: true,
    safeExamBrowser: true,
    browserExamKeys: "ab",
    scoreReports: true,
    commentsShown: true,
    marking: { markers: 2, tolerance: "1", resolution: "mean" },
    contextValues: { cohort: { base: { string: "north" } } },
    cohortScores: [],
  };
  const sent = (of: Partial<ExaminationInFull>) => {
    const examination = { ...held, ...of };
    return Object.keys(
      changeOf(withFixed(every, examination), examination),
    ).sort();
  };
  const ever = ["marker_comments_shown", "score_reports", "title"];
  const untilRelease = ["candidates_read", "rank"];
  const untilClose = [
    "browser_exam_keys",
    "closes_at",
    "ends_at",
    "offered_needs",
    "opens_at",
    "part_schedule",
  ];
  expect(sent({})).toEqual(
    [
      ...ever,
      ...untilRelease,
      ...untilClose,
      "admitted_by",
      "answers_final_when_chosen",
      "attempt_limit",
      "break_minutes",
      "candidates_may_cancel",
      "context_values",
      "device_check",
      "end_waits_for_answers",
      "marking",
      "results_released",
      "score_board",
      "solutions_shown",
      "start_code_minutes",
      "test",
      "test_version",
      "time_warning_minutes",
    ].sort(),
  );
  expect(sent({ state: "published" })).toEqual(
    [...ever, ...untilRelease, ...untilClose].sort(),
  );
  expect(sent({ state: "closed" })).toEqual([...ever, ...untilRelease].sort());
  expect(
    sent({ state: "closed", first_released_at: "2027-01-13T08:00:00Z" }),
  ).toEqual(ever);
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
      { ...settings, marking: { ...settings.marking, resolution: "mean" } },
      held,
    ),
  ).toEqual({ marking: { resolution: "mean" } });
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
  const earlier = "2027-01-16T00:00:00.000Z";
  expect(changeOf({ ...settings, opensAt: earlier }, held)).toEqual({
    opens_at: earlier,
  });
});
