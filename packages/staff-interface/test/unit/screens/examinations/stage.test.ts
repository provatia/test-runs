import { expect, test } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import {
  shownOpening,
  shownOpenTimes,
  stageOf,
} from "../../../../src/screens/examinations/stage.ts";

const PAST = "2020-01-01T08:00:00Z";
const TO_COME = "2999-01-01T08:00:00Z";

test("a published examination runs once it has opened", () => {
  const published = { state: "published", candidates_read: "score" } as const;
  expect(stageOf({ ...published, opens_at: TO_COME })).toBe("published");
  expect(stageOf({ ...published, opens_at: PAST })).toBe("running");
});

test("a closed examination is marked first, then released, then done", () => {
  const closed = {
    state: "closed",
    opens_at: PAST,
    candidates_read: "score",
    entries_unreleased: 3,
  } as const;
  expect(stageOf({ ...closed, responses_to_mark: 2 })).toBe("marking");
  expect(stageOf({ ...closed, responses_to_mark: 0 })).toBe("releasing");
  expect(stageOf({ ...closed, entries_not_final: 2 })).toBe("releasing");
  expect(stageOf({ ...closed, entries_not_final: 3 })).toBe("awaiting");
  expect(stageOf({ ...closed, entries_unreleased: 0 })).toBe("done");
});

test("results that candidates read nothing of wait for nobody", () => {
  expect(
    stageOf({
      state: "closed",
      opens_at: PAST,
      candidates_read: "nothing",
      responses_to_mark: 0,
      entries_unreleased: 3,
    }),
  ).toBe("done");
});

test("an open examination whose closing time has passed is not said to be open until then", () => {
  expect(shownOpening(PAST, EXAMINATIONS, "en")).toBe(
    EXAMINATIONS.examinations.startsNobody,
  );
  expect(shownOpening(TO_COME, EXAMINATIONS, "en")).toMatch(/^Open until /);
});

/**
 * platform/staff-interface/examinations#Closed before its time
 * platform/staff-interface/examinations#Published by mistake
 */
test("a closed examination was open until its close, where that came before the time stated, or never", () => {
  const at = (hour: number, minute = 0) =>
    new Date(2020, 0, 8, hour, minute).toISOString();
  const closedAt = (closed?: string) =>
    shownOpenTimes(
      {
        opens_at: at(8),
        closes_at: at(12),
        ...(closed === undefined ? {} : { closed_at: closed }),
      },
      EXAMINATIONS,
      "en",
    );
  expect(closedAt(at(10, 12))).toMatch(/, 08:00 – 10:12$/);
  expect(closedAt(at(12, 1))).toMatch(/, 08:00 – 12:00$/);
  expect(closedAt()).toMatch(/, 08:00 – 12:00$/);
  expect(closedAt(at(7, 59))).toBe(EXAMINATIONS.examinations.neverOpened);
});

test("the keys in doubt of a closed examination come after its release", () => {
  const closed = {
    state: "closed",
    opens_at: PAST,
    candidates_read: "score",
    keys_in_doubt: 1,
  } as const;
  expect(stageOf({ ...closed, entries_unreleased: 3 })).toBe("releasing");
  expect(
    stageOf({ ...closed, entries_unreleased: 3, entries_not_final: 3 }),
  ).toBe("checking");
  expect(stageOf(closed)).toBe("checking");
});

// platform/staff-interface/examinations#Cohort scores refused
test("a closed examination whose cohort scores were refused stands before its release", () => {
  const closed = {
    state: "closed",
    opens_at: PAST,
    candidates_read: "score",
    responses_to_mark: 0,
    entries_unreleased: 30,
  } as const;
  expect(stageOf({ ...closed, cohort_scores_refused: "source_missing" })).toBe(
    "scoring",
  );
  expect(stageOf(closed)).toBe("releasing");
  expect(
    EXAMINATIONS.examinations.cohortRefused(
      EXAMINATIONS.results.cohort.refusals.source_missing,
    ),
  ).toBe(
    "Its cohort scores could not be computed: one attempt has no value of the outcome standardised, or waits for a score it rests on.",
  );
});
