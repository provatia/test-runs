import type { Examination } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { contextOf } from "../../../../../src/forms/attempt-context.tsx";
import {
  changeOf,
  creationOf,
  likenessOf,
  NEW_SETTINGS,
  settingsOf,
} from "../../../../../src/screens/examinations/settings/settings.ts";

/** Context variables, the last of which no field can show. */
const VALUES: Readonly<Record<string, object>> = {
  cohort: { base: { string: "north" } },
  room: { base: { integer: 4 } },
  seats: { list: { integer: [1, 2] } },
};

/** A draft examination, as the API returns one. */
const EXAMINATION: Examination = {
  id: "exm_1",
  title: "Mars",
  test: "cnt_1",
  test_version: 2,
  opens_at: "2027-01-11T08:00:00Z",
  closes_at: "2027-01-11T10:00:00Z",
  ends_at: "2027-01-11T12:00:00Z",
  attempt_limit: 1,
  offered_needs: [],
  other_offered: [],
  candidates_read: "score",
  admitted_by: "invigilator",
  device_check: "none",
  end_waits_for_answers: false,
  answers_final_when_chosen: false,
  time_warning_minutes: 5,
  results_released: "by_staff",
  candidates_may_cancel: false,
  score_board: false,
  safe_exam_browser: false,
  score_reports: false,
  marker_comments_shown: false,
  marking: { markers: 1 },
  state: "draft",
  created_at: "2026-12-01T08:00:00Z",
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
    endsAt: undefined,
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

test("the time of the solutions is sent only where candidates read them, and only when it is not the close", () => {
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
    creationOf({ ...NEW_SETTINGS, reads: "score_responses_and_solutions" }),
  ).not.toHaveProperty("solutions_shown");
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
  ).not.toHaveProperty("candidates_may_cancel");
  const offered = { ...EXAMINATION, candidates_may_cancel: true };
  expect(
    changeOf({ ...settingsOf(offered), reads: "nothing" }, offered),
  ).toEqual({ candidates_read: "nothing", candidates_may_cancel: false });
  expect(creationOf(NEW_SETTINGS)).not.toHaveProperty("candidates_may_cancel");
});

test("results are issued as score reports where candidates read something of them, and no longer once they read nothing", () => {
  const issuing = { ...settingsOf(EXAMINATION), scoreReports: true };
  expect(changeOf(issuing, EXAMINATION)).toEqual({ score_reports: true });
  expect(creationOf({ ...NEW_SETTINGS, scoreReports: true })).toMatchObject({
    score_reports: true,
  });
  expect(
    creationOf({ ...NEW_SETTINGS, reads: "nothing", scoreReports: true }),
  ).not.toHaveProperty("score_reports");
  expect(creationOf(NEW_SETTINGS)).not.toHaveProperty("score_reports");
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
  ).not.toHaveProperty("marker_comments_shown");
  expect(creationOf(NEW_SETTINGS)).not.toHaveProperty("marker_comments_shown");
  const shown = { ...EXAMINATION, marker_comments_shown: true };
  expect(changeOf({ ...settingsOf(shown), reads: "nothing" }, shown)).toEqual({
    candidates_read: "nothing",
    marker_comments_shown: false,
  });
  expect(likenessOf(shown, ["examinations:write"]).commentsShown).toBe(true);
});

test("a variable that takes a value of another type is rid of the one before", () => {
  const settings = {
    ...settingsOf(EXAMINATION),
    context: contextOf(undefined, {
      cohort: { base: { string: "north" } },
      room: { base: { string: "4B" } },
    }),
  };
  expect(changeOf(settings, EXAMINATION)).toEqual({
    context_values: { room: { base: { integer: null, string: "4B" } } },
  });
});

test("a value no field can show is named, and left as it is", () => {
  expect(settingsOf(EXAMINATION).context.others).toEqual(["seats"]);
});

test("a creation leaves out what is missing, for the API to ask for", () => {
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
    marking: { markers: 1 },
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

/** platform/staff-interface#Support offered through the API */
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

/** platform/examinations#Answers final when chosen */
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

/** platform/examinations#Exposure limit */
test("an exposure limit is read, created, changed, and removed as the examination states it", () => {
  const limited = { ...EXAMINATION, exposure_limit_percent: 40 };
  expect(settingsOf(limited).exposureLimit).toBe("40");
  expect(settingsOf(EXAMINATION).exposureLimit).toBe("");
  expect(
    creationOf({ ...NEW_SETTINGS, title: "UTBK", exposureLimit: " 40 " }),
  ).toMatchObject({ exposure_limit_percent: 40 });
  expect(creationOf({ ...NEW_SETTINGS, title: "UTBK" })).not.toHaveProperty(
    "exposure_limit_percent",
  );
  expect(
    changeOf({ ...settingsOf(EXAMINATION), exposureLimit: "40" }, EXAMINATION),
  ).toEqual({ exposure_limit_percent: 40 });
  expect(
    changeOf({ ...settingsOf(limited), exposureLimit: "" }, limited),
  ).toEqual({ exposure_limit_percent: null });
});

/** platform/staff-interface#Limit stated */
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

/** platform/examinations#Subtests of SIMAK UI */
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
    opensAt: part.opensAt?.replace("03-14", "03-15"),
    closesAt: part.closesAt?.replace("03-14", "03-15"),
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
