/** More time for a candidate, and for everyone who writes. */
import type {
  ObservationCounts,
  ObservedEntry,
} from "@provatia/platform-client";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { InvigilatedEntry } from "../../../../../src/screens/examinations/invigilation/entry.tsx";
import { Invigilation } from "../../../../../src/screens/examinations/invigilation/screen.tsx";
import { Toasts } from "../../../../../src/toast.tsx";
import {
  answerRequests,
  press,
  settle,
  shownButton,
  showScreen,
} from "../../../../support.tsx";
import { choose, DRAFT, EMPTY_ROOM } from "../support.ts";

const WORDS = EXAMINATIONS.invigilation;

const INVIGILATOR = {
  assignments: [],
  roles: ["invigilator"],
  scopes: ["invigilation:read", "invigilation:write"],
} as const;

/** The room of one who writes, whose time runs in `units`. */
function counted(units: readonly string[]): ObservationCounts {
  return {
    ...EMPTY_ROOM,
    writing: 1,
    longest_remaining_seconds: 1200,
    timed_units: units,
  };
}

/** Ani, who writes, with 20 minutes left in each of `units`. */
function writing(units: readonly string[]): ObservedEntry {
  return {
    id: "ent_Ani",
    candidate_record: "cnd_Ani",
    name: "Ani",
    room: null,
    state: "admitted",
    attempt: {
      id: "att_1",
      state: "in_progress",
      break_held: false,
      cut_short: false,
      items_presented: 3,
      items_responded: 2,
      remaining_times: units.map((identifier) => ({
        identifier,
        seconds: 1200,
      })),
      seconds_left: 1200,
    },
  };
}

/** The test, which limits the whole and one section of it. */
const TEST = {
  timed_units: [
    { identifier: "assembled-tst_1", title: "Physics", maximum_seconds: 7200 },
    { identifier: "S1", title: "Mechanics", maximum_seconds: 1800 },
  ],
};

/** The screens that give more time, each with what opens the choice of it. */
const SCREENS = [
  {
    of: "a candidate",
    screen: <InvigilatedEntry id="exm_1" entry="ent_Ani" me={INVIGILATOR} />,
    opener: WORDS.moreTime,
    path: "/v1/examinations/exm_1/entries/ent_Ani/time",
    said: WORDS.gaveOne("5 minutes", "Ani"),
  },
  {
    of: "everyone",
    screen: <Invigilation id="exm_1" me={INVIGILATOR} arePhotosHeld={false} />,
    opener: WORDS.wholeRoom,
    path: "/v1/examinations/exm_1/time",
    said: WORDS.gaveEveryone("5 minutes", 1),
  },
] as const;

/**
 * Answers for a candidate whose time runs in `units`, and for their room;
 * returns the times given, each with where it was sent.
 */
function answerFor(units: readonly string[]): (readonly [string, unknown])[] {
  const given: (readonly [string, unknown])[] = [];
  answerRequests((path, body) => {
    if (body !== undefined) {
      given.push([path, JSON.parse(body)]);
      return { changed: 1, on_break: 0, still_suspended: 0, not_changed: [] };
    }
    return path === "/v1/examinations/exm_1"
      ? { ...DRAFT, state: "published" }
      : path.endsWith("/counts")
        ? counted(units)
        : path.endsWith("/entries/ent_Ani/observation")
          ? writing(units)
          : path.endsWith("/record")
            ? {
                happenings: [
                  {
                    type: "time_granted",
                    actor: "assessment_platform",
                    occurred_at: "2027-01-11T08:30:00Z",
                    unit: "S1",
                    seconds: 300,
                  },
                ],
              }
            : path === `/v1/tests/${DRAFT.test}?version=1`
              ? TEST
              : { data: [] };
  });
  return given;
}

/** platform/staff-interface/accessibility#Paused and resumed with the keyboard */
test("the button that resumes a candidate has the focus once they are paused with the keyboard, and the one that pauses them after", async () => {
  let entry = writing(["P1"]);
  answerRequests((path, body) => {
    if (body === undefined && path.endsWith("/entries/ent_Ani/observation")) {
      return entry;
    }
    if (path.endsWith("/suspension") || path.endsWith("/resumption")) {
      const state = path.endsWith("/suspension") ? "suspended" : "in_progress";
      entry = {
        ...entry,
        attempt: { ...entry.attempt, state },
      } as ObservedEntry;
    }
    return path === "/v1/examinations/exm_1"
      ? { ...DRAFT, state: "published" }
      : path.endsWith("/record")
        ? { happenings: [] }
        : { data: [] };
  });
  const { host } = showScreen(<Toasts>{SCREENS[0].screen}</Toasts>);
  (await shownButton(host, WORDS.pause)).focus();
  await userEvent.keyboard("{Enter}");
  await shownButton(host, WORDS.resume);
  expect(document.activeElement?.textContent).toBe(WORDS.resume);
  settle();
  await userEvent.keyboard("{Enter}");
  await shownButton(host, WORDS.pause);
  expect(document.activeElement?.textContent).toBe(WORDS.pause);
});

/** platform/staff-interface/invigilation#Test whose parts alone have a limit */
test.for(SCREENS)(
  "time for $of goes to the part whose time runs, where the whole test has no limit",
  async ({ screen, opener, path }) => {
    const given = answerFor(["P1"]);
    const { host } = showScreen(<Toasts>{screen}</Toasts>);
    press(await shownButton(host, opener));
    press(await shownButton(host, WORDS.giveMinutes("5 minutes")));
    await expect
      .poll(() => given)
      .toEqual([[path, { seconds: 300, unit: "P1" }]]);
  },
);

/** platform/staff-interface/invigilation#Time of the whole test and of a section */
test.for(SCREENS)(
  "time for $of is added to the whole test unless a section is chosen, each by its title",
  async ({ screen, opener, path, said }) => {
    const given = answerFor(
      TEST.timed_units.map(({ identifier }) => identifier),
    );
    const { host } = showScreen(<Toasts>{screen}</Toasts>);
    const give = async () => {
      press(await shownButton(host, opener));
      press(await shownButton(host, WORDS.giveMinutes("5 minutes")));
    };
    await give();
    await expect.poll(() => document.body.textContent).toContain(said);

    press(await shownButton(host, opener));
    const select = () => host.querySelector("select");
    await expect
      .poll(() => [...(select()?.options ?? [])].map(({ text }) => text))
      .toEqual(["Physics", "Mechanics"]);
    choose(host, WORDS.unit, "S1");
    press(await shownButton(host, WORDS.giveMinutes("5 minutes")));

    await expect
      .poll(() => given)
      .toEqual([
        [path, { seconds: 300, unit: "assembled-tst_1" }],
        [path, { seconds: 300, unit: "S1" }],
      ]);
  },
);

/**
 * platform/staff-interface/invigilation#More time while everyone is paused
 * platform/staff-interface/invigilation#More time before everyone has begun
 * platform/staff-interface/accessibility#More time heard before it is given
 */
test("time for everyone is offered while everyone is paused", async () => {
  const given: (readonly [string, unknown])[] = [];
  answerRequests((path, body) => {
    if (body !== undefined) {
      given.push([path, JSON.parse(body)]);
      return { changed: 3, on_break: 0, still_suspended: 0, not_changed: [] };
    }
    return path === "/v1/examinations/exm_1"
      ? { ...DRAFT, state: "published" }
      : path.endsWith("/counts")
        ? { ...EMPTY_ROOM, suspended: 3, timed_units: ["P1"] }
        : { data: [] };
  });
  const { host } = showScreen(<Toasts>{SCREENS[1].screen}</Toasts>);
  press(await shownButton(host, WORDS.wholeRoom));
  const five = await shownButton(host, WORDS.giveMinutes("5 minutes"));
  expect(host.textContent).toContain(WORDS.timeReaches);
  await expect.element(five).toHaveAccessibleDescription(WORDS.timeStays);
  press(five);
  await expect
    .poll(() => given)
    .toEqual([[SCREENS[1].path, { seconds: 300, unit: "P1" }]]);
});

/** platform/staff-interface/invigilation#Time asked for again after a lost answer */
test("time for everyone whose answer was lost is asked for once more under its key, and said to have been given", async () => {
  const keys: (string | null)[] = [];
  answerRequests((path, body, headers) => {
    if (body !== undefined) {
      keys.push(headers.get("idempotency-key"));
      if (keys.length === 1) {
        throw new TypeError("Failed to fetch");
      }
      return { changed: 0, on_break: 0, still_suspended: 0, not_changed: [] };
    }
    return path === "/v1/examinations/exm_1"
      ? { ...DRAFT, state: "published" }
      : path.endsWith("/counts")
        ? counted(["P1"])
        : { data: [] };
  });
  const { host } = showScreen(<Toasts>{SCREENS[1].screen}</Toasts>);
  const give = async () => {
    press(await shownButton(host, WORDS.wholeRoom));
    press(await shownButton(host, WORDS.giveMinutes("5 minutes")));
  };
  await give();
  await expect.poll(() => host.querySelector("[role=alert]")).not.toBeNull();
  await give();

  await expect
    .poll(() => document.body.textContent)
    .toContain("It was given already");
  expect(keys[1]).toBe(keys[0]);
});

test("what is left to a candidate, and what they were given, name the unit by its title", async () => {
  answerFor(TEST.timed_units.map(({ identifier }) => identifier));
  const { host } = showScreen(SCREENS[0].screen);
  const lists = () =>
    [...host.querySelectorAll("li")].map(({ textContent }) => textContent);
  await expect
    .poll(lists)
    .toEqual([
      "Physics 0:20:00",
      "Mechanics 0:20:00",
      expect.stringContaining(", Mechanics, "),
    ]);
});
