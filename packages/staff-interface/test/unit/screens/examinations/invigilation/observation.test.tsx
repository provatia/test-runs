import { pressEnterAt } from "@provatia/browser-testing/keys";
import type {
  ObservationCounts,
  ObservedEntry,
  Scope,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";
import { expect, onTestFinished, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ReadsOfScreen } from "../../../../../src/api/reads.tsx";
import { ENGLISH } from "../../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { InvigilatedEntry } from "../../../../../src/screens/examinations/invigilation/entry.tsx";
import { Everyone } from "../../../../../src/screens/examinations/invigilation/everyone.tsx";
import { IncidentForm } from "../../../../../src/screens/examinations/invigilation/incident-form.tsx";
import { useObservedRoom } from "../../../../../src/screens/examinations/invigilation/observation.ts";
import { Invigilation } from "../../../../../src/screens/examinations/invigilation/screen.tsx";
import { WrittenDown } from "../../../../../src/screens/examinations/invigilation/written-down.tsx";
import {
  shownAt,
  shownClock,
  shownEnd,
  shownRemaining,
} from "../../../../../src/time/shown.ts";
import { Toasts } from "../../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  heldAnswer,
  press,
  refused,
  refuseRequests,
  settle,
  shownButton,
  showScreen,
} from "../../../../support.tsx";
import { choose, DRAFT, EMPTY_ROOM, roomWith } from "../support.ts";

/** Shows or hides the page, as the browser does as its tab is left. */
function turn(visibilityState: "visible" | "hidden"): void {
  vi.spyOn(document, "visibilityState", "get").mockReturnValue(visibilityState);
  document.dispatchEvent(new Event("visibilitychange"));
}

/** A staff member whose roles give `scopes`, with no assignment. */
function staff(scopes: readonly Scope[]) {
  return { assignments: [], roles: [], scopes };
}

/** The counts of a room of `waiting` who wait and `writing` who write. */
function counted(waiting: number, writing = 0, onBreak = 0): ObservationCounts {
  return { ...EMPTY_ROOM, waiting, writing, on_break: onBreak };
}

/** When somebody was paused. */
const PAUSED = "2027-01-11T08:12:00Z";

/** Until when candidates start an examination that was resumed. */
const CLOSES = "2027-01-17T08:30:00Z";

/** An examination without rooms, as its screens read it. */
const PLANETS = {
  id: "exm_1",
  title: "Planets",
  state: "published",
  closes_at: "2047-01-17T08:30:00Z",
  rooms: [],
};

/** What the API answers of {@link PLANETS}, in which `waiting` wait. */
function room(
  waiting: readonly ObservedEntry[],
  writing = 0,
): (path: string) => unknown {
  return (path) =>
    path === "/v1/examinations/exm_1"
      ? PLANETS
      : path.includes("/observation/counts")
        ? counted(waiting.length, writing)
        : path.includes("standing=waiting")
          ? { data: waiting }
          : { data: [] };
}

/** The invigilation screen, to a staff member whose roles give `scopes`. */
function screenTo(...scopes: readonly Scope[]): ReactNode {
  return <Invigilation id="exm_1" me={staff(scopes)} arePhotosHeld={false} />;
}

/** An entry that waits, named `name`. */
function entry(name: string): ObservedEntry {
  return {
    id: `ent_${name}`,
    candidate_record: `cnd_${name}`,
    name,
    room: null,
    state: "waiting",
  };
}

/** platform/staff-interface/invigilation#Invigilation screen in a hidden tab */
test("an observation is read every 2 seconds while the page is shown, not while it is hidden, and at once when it is shown again", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });
  const requests = answerRequests(room([entry("Ani")]));
  function Follower(): ReactNode {
    return useObservedRoom("exm_1", undefined).value?.waiting.length;
  }
  const { host } = showScreen(<Follower />);
  await expect.poll(() => host.textContent).toBe("1");
  await vi.advanceTimersByTimeAsync(1500);
  await drawn();
  expect(requests()).toHaveLength(2);
  await vi.advanceTimersByTimeAsync(500);
  await expect.poll(() => requests().length).toBe(4);

  turn("hidden");
  await vi.advanceTimersByTimeAsync(60_000);
  expect(requests()).toHaveLength(4);

  turn("visible");
  await expect.poll(() => requests().length).toBe(6);
});

test("an entry of which nothing changed stays the same object from one reading to the next", async () => {
  let since = "2027-01-11T08:00:00Z";
  answerRequests((path) =>
    room([entry("Ani"), { ...entry("Budi"), waiting_began_at: since }])(path),
  );
  const readings: (readonly ObservedEntry[])[] = [];
  const held: { reload?: () => void } = {};
  function Follower(): ReactNode {
    const observation = useObservedRoom("exm_1", undefined);
    held.reload = observation.reload;
    const waiting = observation.value?.waiting;
    if (waiting !== undefined && waiting !== readings.at(-1)) {
      readings.push(waiting);
    }
    return null;
  }
  showScreen(<Follower />);
  await expect.poll(() => readings.length).toBe(1);
  since = "2027-01-11T08:05:00Z";
  held.reload?.();
  await expect.poll(() => readings.length).toBe(2);
  const [first, second] = readings;
  expect(second?.[0]).toBe(first?.[0]);
  expect(second?.[1]?.waiting_began_at).toBe("2027-01-11T08:05:00Z");
});

/** platform/staff-interface/invigilation#Candidate who waits on */
test("the minutes of who waits go on, though nothing else of them changes", async () => {
  vi.useFakeTimers({
    toFake: ["Date", "setTimeout", "clearTimeout"],
    now: new Date("2027-01-11T08:00:05Z"),
  });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  const waiting = [
    { ...entry("Ani"), waiting_began_at: "2027-01-11T08:00:00Z" },
  ];
  answerRequests(room(waiting));
  const { host } = showScreen(screenTo("invigilation:read"));
  const words = EXAMINATIONS.invigilation;
  await expect.poll(() => host.textContent).toContain(words.justCame);

  vi.setSystemTime(new Date("2027-01-11T08:07:05Z"));
  await vi.advanceTimersByTimeAsync(2_000);

  await expect.poll(() => host.textContent).toContain(words.waits("7 minutes"));
});

/**
 * What the room of an examination of `writing` who write and 2 who wait
 * asks for at its first reading.
 */
async function firstReading(writing: number): Promise<readonly string[]> {
  const requests = answerRequests(room([entry("Ani"), entry("Budi")], writing));
  const { host, show } = showScreen(screenTo("invigilation:read"));
  await expect
    .poll(() => host.textContent)
    .toContain(EXAMINATIONS.invigilation.writingCount(writing, writing + 2));
  show(null);
  return [...requests()].sort();
}

/** platform/staff-interface/actions#Candidate who begins as everyone is paused */
test("pausing everyone reaches the room and not those counted, and says how many it paused", async () => {
  const sent: [string, string | undefined][] = [];
  answerRequests((path, body) => {
    if (path.endsWith("/suspension")) {
      sent.push([path, body]);
      return { changed: 3, on_break: 0, still_suspended: 0, not_changed: [] };
    }
    return room([], 2)(path);
  });
  const { host } = showScreen(
    <Toasts>{screenTo("invigilation:read", "invigilation:write")}</Toasts>,
  );
  const words = EXAMINATIONS.invigilation;
  (await shownButton(host, words.wholeRoom)).click();
  (await shownButton(host, words.pauseEveryone(2))).click();
  await expect
    .poll(() => document.body.textContent)
    .toContain(words.pausedCount(3));
  expect(sent).toEqual([["/v1/examinations/exm_1/suspension", undefined]]);
});

/**
 * platform/staff-interface/invigilation#Attempts resumed one by one
 * platform/staff-interface/invigilation#Invigilator of one room of a paused examination
 * platform/staff-interface/invigilation#Resumed past the end of admission
 * platform/staff-interface/accessibility#Examination resumed with the keyboard
 */
test("while the whole examination is paused, the room says that nobody can start, and who may resumes it in every room", async () => {
  onTestFinished(() => sessionStorage.clear());
  const sent: [string, string | undefined][] = [];
  let isPaused = true;
  let covers = false;
  answerRequests((path, body) => {
    if (path.endsWith("/resumption")) {
      sent.push([path, body]);
      isPaused = false;
      return {
        changed: 0,
        on_break: 0,
        still_suspended: 0,
        not_changed: [],
        closes_at: CLOSES,
      };
    }
    return path === "/v1/examinations/exm_1"
      ? {
          ...PLANETS,
          covers_every_entry: covers,
          entries: 28,
          rooms: ["Lab 2", "Lab 3"].map((name) => ({ name, entries: 14 })),
        }
      : path.includes("/observation/counts")
        ? { ...counted(0, 14), examination_suspended: isPaused }
        : { data: [] };
  });
  const words = EXAMINATIONS.invigilation;
  /** The screen of who is assigned to `room`, or to every one. */
  const shownTo = (room: string | null) => {
    covers = room === null;
    return showScreen(
      <Toasts>
        <Invigilation
          id="exm_1"
          me={{
            ...staff(["invigilation:read", "invigilation:write"]),
            assignments: [{ examination: "exm_1", room }],
          }}
          arePhotosHeld={false}
        />
      </Toasts>,
    );
  };
  const headingOf = (host: HTMLElement) =>
    host.querySelector("h1")?.textContent;

  const bound = shownTo("Lab 2");
  await expect.poll(() => headingOf(bound.host)).toBe(words.wholePaused);
  expect(bound.host.textContent).toContain(words.nobodyStarts);
  expect(bound.host.textContent).toContain(words.whoResumesWhole);
  expect(bound.host.textContent).not.toContain(words.resumeWhole);
  bound.show(null);

  const { host } = shownTo(null);
  await expect.poll(() => headingOf(host)).toBe(words.wholePaused);
  choose(host, words.room, "Lab 2");
  const resume = await shownButton(host, words.resumeWhole);
  resume.focus();
  press(resume);

  await expect.poll(() => headingOf(host)).toBe(words.allIsWell);
  expect(resume.isConnected).toBe(false);
  expect(host.contains(document.activeElement)).toBe(true);
  expect(sent).toEqual([
    [
      "/v1/examinations/exm_1/resumption",
      JSON.stringify({ leave_narrower: true }),
    ],
  ]);
  expect(host.textContent).not.toContain(words.nobodyStarts);
  expect(document.body.textContent).toContain(
    words.wholeResumed(shownEnd(CLOSES, "en")),
  );
});

/** platform/staff-interface/invigilation#Paused past the end of admission */
test.each([
  { closesIn: 1, coming: 3, moves: true },
  { closesIn: -1, coming: 3, moves: true },
  { closesIn: -1, coming: 0, moves: false },
  { closesIn: 30, coming: 3, moves: false },
])(
  "of a paused room in which nobody starts after $closesIn hours, with $coming to come, the page says that this hour moves: $moves",
  async ({ closesIn, coming, moves }) => {
    const closes = new Date(Date.now() + closesIn * 3_600_000).toISOString();
    answerRequests((path) =>
      path === "/v1/examinations/exm_1"
        ? {
            ...PLANETS,
            closes_at: closes,
            rooms: [{ name: "Aula", entries: 3 }],
          }
        : path.includes("/observation/counts")
          ? {
              ...EMPTY_ROOM,
              absent: 3,
              still_to_come: coming,
              examination_suspended: true,
            }
          : { data: [] },
    );
    const { host } = showScreen(
      screenTo("invigilation:read", "invigilation:write"),
    );
    const words = EXAMINATIONS.invigilation;
    await expect
      .poll(() => host.querySelector("h1")?.textContent)
      .toBe(words.wholePaused);
    expect(host.textContent.includes(words.startMoves)).toBe(moves);
    expect(host.textContent).not.toContain(words.roomIsOver);
  },
);

/** platform/staff-interface/invigilation#End of admission in the lead */
test.each([
  { what: "who waits", stands: { waiting: 1 }, isSaid: true },
  { what: "who has not started", stands: { not_started: 1 }, isSaid: true },
  { what: "who is still to come", stands: { still_to_come: 2 }, isSaid: true },
  { what: "those who write alone", stands: { writing: 4 }, isSaid: false },
])(
  "until when candidates can start is said beside $what: $isSaid",
  async ({ stands, isSaid }) => {
    const end = new Date(Date.now() + 3_600_000).toISOString();
    answerRequests((path) =>
      path === "/v1/examinations/exm_1"
        ? { ...PLANETS, closes_at: end, covers_every_entry: true }
        : path.includes("/observation/counts")
          ? { ...EMPTY_ROOM, absent: 9, ...stands }
          : { data: [] },
    );
    const words = EXAMINATIONS.invigilation;
    const { host } = showScreen(screenTo("invigilation:read"));
    await expect.poll(() => host.textContent).toContain(words.everyone);
    expect(
      host.textContent.includes(words.startUntil(shownEnd(end, "en"))),
    ).toBe(isSaid);
  },
);

/** platform/staff-interface/invigilation#Incident of a colleague */
test("an incident a colleague records is shown within 5 seconds", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  const incidents: object[] = [];
  answerRequests((path) =>
    path.startsWith("/v1/examinations/exm_1/incidents")
      ? { data: incidents }
      : undefined,
  );
  const { host } = showScreen(<WrittenDown id="exm_1" />);
  await drawn();
  expect(host.textContent).toBe("");
  incidents.push({
    id: "inc_1",
    entry: "ent_Ani",
    name: "Ani",
    occurred_at: "2027-01-11T08:05:00Z",
    text: "The light failed.",
  });
  await vi.advanceTimersByTimeAsync(4_000);
  await expect.poll(() => host.textContent).toContain("The light failed.");
});

/** platform/staff-interface/invigilation#Power cut written down for a room */
test("what happened to a room is written down once from the whole room, and named by it", async () => {
  sessionStorage.setItem("provatia-room exm_1", "Lab 2");
  onTestFinished(() => {
    sessionStorage.removeItem("provatia-room exm_1");
  });
  const cut = {
    id: "inc_1",
    room: "Lab 2",
    occurred_at: "2027-01-11T08:05:00Z",
    text: "Power cut",
  };
  const rooms = ["Lab 2", "Lab 3"].map((name) => ({
    name,
    entries: 1,
    without_attempt: 0,
  }));
  answerRequests((path) =>
    path === "/v1/examinations/exm_1"
      ? {
          ...PLANETS,
          covers_every_entry: true,
          rooms,
        }
      : path.startsWith("/v1/examinations/exm_1/incidents")
        ? { data: [cut] }
        : room([], 2)(path),
  );
  const { host } = showScreen(
    screenTo("invigilation:read", "invigilation:write"),
  );
  const { incidents, invigilation } = EXAMINATIONS;
  await expect.poll(() => host.textContent).toContain(`Lab 2`);
  (await shownButton(host, invigilation.wholeRoom)).click();
  const ways = () =>
    [...host.ownerDocument.querySelectorAll("a")].filter(
      ({ textContent }) => textContent === incidents.recordHeading,
    );
  await expect.poll(() => ways().length).toBe(2);
  for (const way of ways()) {
    expect(way.getAttribute("href")).toBe(
      "/examinations/exm_1/invigilation/incident?room=Lab+2",
    );
  }
  const written = host.querySelector(
    `[role=list][aria-label="${incidents.title}"], ul[aria-label="${incidents.title}"]`,
  );
  expect(written?.textContent).toContain("Power cut");
  expect(written?.textContent).toContain("Lab 2");
});

/** platform/staff-interface/invigilation#Everyone paused */
test.each([false, true])(
  "while everyone is paused, what happened is written down from beside the way to resume them, the whole being paused: %s",
  async (isWhole) => {
    answerRequests((path) =>
      path === "/v1/examinations/exm_1"
        ? { ...PLANETS, covers_every_entry: true }
        : path.endsWith("/counts")
          ? { ...counted(0, 0), suspended: 2, examination_suspended: isWhole }
          : { data: [] },
    );
    const { incidents, invigilation } = EXAMINATIONS;
    const { host } = showScreen(
      screenTo("invigilation:read", "invigilation:write"),
    );
    await shownButton(
      host,
      isWhole ? invigilation.resumeWhole : invigilation.resumeEveryone(2),
    );
    const ways = [...host.querySelectorAll("a")].filter(
      ({ textContent }) => textContent === incidents.recordHeading,
    );
    expect(ways).toHaveLength(2);
  },
);

/** platform/staff-interface/invigilation#Paused among the counts */
test("whoever is paused is counted while anybody is, and shown by a press", async () => {
  answerRequests((path) => ({
    data: [entry(path.includes("standing=suspended") ? "Ani" : "Budi")],
  }));
  const { filters } = EXAMINATIONS.invigilation;
  const { host, show: showAgain } = showScreen(
    <Everyone
      id="exm_1"
      room="Lab 2"
      counts={{ ...EMPTY_ROOM, suspended: 12 }}
    />,
  );
  await expect.poll(() => host.textContent).toContain("Budi");

  press(buttonOf(host, filters.paused(12)));

  await expect.poll(() => host.textContent).toContain("Ani");
  expect(host.textContent).not.toContain("Budi");

  press(buttonOf(host, filters.paused(12)));
  showAgain(
    <Everyone
      id="exm_1"
      room="Lab 2"
      counts={{ ...EMPTY_ROOM, writing: 12 }}
    />,
  );
  await expect.poll(() => host.textContent).toContain(filters.writing(12));
  expect(host.textContent).not.toContain(filters.paused(0));
});

/** platform/staff-interface/invigilation#Candidate left out as everyone is paused */
test("one who writes on as everyone is paused is named, and not by an identifier", async () => {
  answerRequests((path) =>
    path.endsWith("/suspension")
      ? {
          changed: 1,
          not_changed: [
            { entry: "ent_Ani", reason: "kernel_unavailable", detail: "" },
          ],
        }
      : path.startsWith("/v1/examinations/exm_1/entries")
        ? { data: [entry("Ani")] }
        : room([], 2)(path),
  );
  const { host } = showScreen(
    screenTo("invigilation:read", "invigilation:write"),
  );
  const words = EXAMINATIONS.invigilation;
  (await shownButton(host, words.wholeRoom)).click();
  (await shownButton(host, words.pauseEveryone(2))).click();
  const left = () => host.querySelector("[role=alert]");
  await expect.poll(() => left()?.querySelector("a")?.textContent).toBe("Ani");
  expect(left()?.textContent).toContain(ENGLISH.problems.kernel_unavailable);
});

/**
 * platform/staff-interface/invigilation#Screen of a room with hours of its own
 * platform/staff-interface/invigilation#Only one room to see
 * platform/staff-interface/invigilation#Assignment forgotten
 * platform/staff-interface/examinations#Room over before the others
 */
test("whoever watches over one room reads its name and hours, and then where its report is, and whoever has none that nobody is theirs", async () => {
  const words = EXAMINATIONS.invigilation;
  const at = (hour: number, minute = 0) =>
    new Date(2027, 0, 16, hour, minute).toISOString();
  const finished = { ...counted(0), completed: 19, absent: 1 };
  vi.useFakeTimers({ toFake: ["Date"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  for (const [hour, room, counts, heading, link] of [
    [
      13,
      "Bandung 2",
      { ...counted(0), absent: 20, still_to_come: 20 },
      words.stillToCome(20),
      null,
    ],
    [
      16,
      "Bandung 2",
      finished,
      words.allHereFinished,
      "/examinations/exm_1/report?room=Bandung+2",
    ],
    // The hours are past, and somebody is still in the room.
    [
      16,
      "Bandung 2",
      { ...finished, cut_off: 1 },
      words.needYou(1).join(" "),
      null,
    ],
    [
      16,
      "Bandung 2",
      { ...finished, suspended: 1 },
      words.needYou(1).join(" "),
      null,
    ],
    [
      16,
      "Bandung 2",
      { ...finished, writing: 1, not_started: 1 },
      words.notStarted(1),
      null,
    ],
    [13, null, counted(0), words.nobodyYours, null],
  ] as const) {
    vi.setSystemTime(at(hour));
    answerRequests((path) =>
      path.includes("/observation/counts")
        ? counts
        : path.includes("/observation") || path.includes("/incidents")
          ? { data: [] }
          : {
              ...PLANETS,
              opens_at: at(8),
              closes_at: at(17),
              covers_every_entry: false,
              entries: counts.absent + counts.completed,
              rooms:
                room === null
                  ? []
                  : [
                      {
                        name: room,
                        opens_at: at(13),
                        closes_at: at(13, 30),
                        entries: 20,
                      },
                      // Named beforehand, and nobody is in it to watch over.
                      { name: "Bandung 3", entries: 0 },
                    ],
            },
    );
    const { host, show } = showScreen(
      <Invigilation
        id="exm_1"
        me={{
          ...staff(["invigilation:read"]),
          roles: ["invigilator"],
          assignments: room === null ? [] : [{ examination: "exm_1", room }],
        }}
        arePhotosHeld={false}
      />,
    );

    await expect
      .poll(() => host.querySelector("h1")?.textContent)
      .toBe(heading);
    expect(host.textContent.includes("13:00 – 13:30")).toBe(
      room !== null && link === null,
    );
    expect(host.querySelector("select")).toBeNull();
    if (room !== null) {
      expect(host.querySelector(".staff-lead")?.textContent).toContain(room);
    }
    expect(host.textContent.includes(words.askForRoom)).toBe(room === null);
    expect(
      host.querySelector("a[href*=report]")?.getAttribute("href") ?? null,
    ).toBe(link);
    show(null);
  }
});

/** platform/staff-interface/invigilation#Examination published before its candidates are entered */
test("whoever covers an examination without an entry reads that nobody takes it yet, and no count", async () => {
  answerRequests((path) =>
    path === "/v1/examinations/exm_1"
      ? { ...DRAFT, state: "published" }
      : room([])(path),
  );
  const { host } = showScreen(screenTo("invigilation:read"));
  const words = EXAMINATIONS.invigilation;
  await expect
    .poll(() => host.querySelector("h1")?.textContent)
    .toBe(words.nobodyTakesIt);
  expect(host.textContent).not.toContain(words.writingCount(0, 0));
  expect(host.textContent).not.toContain(words.askForRoom);
});

/** platform/staff-interface/examinations#One of two withdrawn */
test.each([
  ["writes", { writing: 1 }, EXAMINATIONS.invigilation.writingCount(1, 1)],
  ["has finished", { completed: 1 }, EXAMINATIONS.invigilation.mayClose],
])(
  "whoever was withdrawn is not counted beside the one who %s",
  async (_, standing, said) => {
    answerRequests((path) =>
      path === "/v1/examinations/exm_1"
        ? { ...DRAFT, state: "published" }
        : path.endsWith("/counts")
          ? { ...EMPTY_ROOM, ...standing, withdrawn: 1 }
          : { data: [] },
    );
    const { host } = showScreen(screenTo("invigilation:read"));
    await expect.poll(() => host.textContent).toContain(said);
  },
);

/**
 * platform/staff-interface/invigilation#Room that fills
 * platform/staff-interface/invigilation#Room whose hours are later
 */
test.each([
  ["whoever is not here yet", { absent: 2, still_to_come: 1 }, "stillToCome"],
  ["whoever has not started", { absent: 1, not_started: 1 }, "notStarted"],
  [
    "whoever is not here yet before whoever has not started",
    { absent: 1, still_to_come: 1, not_started: 3 },
    "stillToCome",
  ],
  ["nobody whose room opens later", { absent: 40 }, undefined],
] as const)(
  "where nobody needs the invigilator, the heading names %s",
  async (_, standing, named) => {
    const words = EXAMINATIONS.invigilation;
    answerRequests((path) =>
      path === "/v1/examinations/exm_1"
        ? PLANETS
        : path.includes("/observation/counts")
          ? {
              ...counted(0, 28),
              longest_remaining_seconds: 4_210,
              ...standing,
            }
          : { data: [] },
    );
    const { host } = showScreen(screenTo("invigilation:read"));
    await expect
      .poll(() => host.querySelector("h1")?.textContent)
      .toBe(named === undefined ? words.allIsWell : words[named](1));
    // Highlighted is only what needs the invigilator.
    expect(host.querySelector("h1 mark")).toBeNull();
    expect(host.textContent).toContain(words.longest(shownRemaining(4_210)));
  },
);

/**
 * platform/staff-interface/invigilation#Room that is done first
 * platform/staff-interface/invigilation#Everyone after the first of two attempts
 * platform/staff-interface/invigilation#Results not chosen yet
 */
test("that an examination can be closed is said of the whole alone, once nobody may take it again or cancel a result", async () => {
  onTestFinished(() => sessionStorage.clear());
  const words = EXAMINATIONS.invigilation;
  const closes = new Date(Date.now() + 3_600_000).toISOString();
  let whole = { ...counted(0, 1), completed: 1, absent: 1 };
  answerRequests((path) =>
    path === "/v1/examinations/exm_1"
      ? {
          ...PLANETS,
          closes_at: closes,
          covers_every_entry: true,
          entries: 3,
          rooms: [roomWith("Lab 1", 1), roomWith("Lab 2", 2)],
        }
      : path.includes("/observation/counts")
        ? path.includes("Lab+1")
          ? { ...counted(0), completed: 1 }
          : whole
        : { data: [] },
  );
  const { host } = showScreen(
    <Invigilation
      id="exm_1"
      me={{ ...staff(["invigilation:read"]), roles: ["administrator"] }}
      arePhotosHeld={false}
    />,
  );
  const said = () => [
    host.querySelector("h1")?.textContent,
    host.querySelector(".staff-lead [role=status]")?.textContent,
  ];
  await expect.poll(said).toEqual([words.allIsWell, ""]);

  choose(host, words.room, "Lab 1");
  await expect.poll(said).toEqual([words.allHereFinished, ""]);

  whole = { ...counted(0), completed: 3, may_start_again: 2 };
  choose(host, words.room, "");
  await expect
    .poll(said)
    .toEqual([
      words.allFinished,
      words.mayStartAgain(2, shownEnd(closes, "en")),
    ]);

  choose(host, words.room, "Lab 1");
  await expect.poll(said).toEqual([words.allHereFinished, ""]);
  whole = { ...whole, may_start_again: 0, may_cancel_result: 2 };
  choose(host, words.room, "");
  await expect
    .poll(said)
    .toEqual([
      words.allFinished,
      words.mayStillChoose(2, shownEnd(closes, "en")),
    ]);

  choose(host, words.room, "Lab 1");
  await expect.poll(said).toEqual([words.allHereFinished, ""]);
  whole = { ...whole, may_cancel_result: 0 };
  choose(host, words.room, "");
  await expect.poll(said).toEqual([words.allFinished, words.mayClose]);
});

/** platform/staff-interface/loading#Connection lost while a screen follows */
test("a connection lost while the room is watched is said once, over those read last", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  answerRequests((path) =>
    path.endsWith("/observation")
      ? { data: [entry("Ani")] }
      : room([], 1)(path),
  );
  const { host } = showScreen(screenTo("invigilation:read"));
  await expect.poll(() => host.textContent).toContain("Ani");
  expect(host.querySelector("h1")?.textContent).toBe(
    EXAMINATIONS.invigilation.allIsWell,
  );

  refuseRequests(() => true);
  await vi.advanceTimersByTimeAsync(4_000);
  const refusals = () => host.querySelectorAll("[role=alert]").length;
  await expect.poll(refusals).toBeGreaterThan(0);
  await drawn();

  expect(host.querySelector("h1")?.textContent).toBe(
    EXAMINATIONS.invigilation.notUpToDate,
  );

  expect(refusals()).toBe(1);
  expect(host.textContent).toContain("Ani");
});

/**
 * platform/staff-interface/loading#Silence while a screen follows
 * platform/staff-interface/loading#Silence that a press does not end
 */
test("a room whose reading gets no answer is headed as not up to date until one comes in time, also where it is tried again", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  const words = EXAMINATIONS.invigilation;
  let answers = Promise.resolve(undefined);
  answerRequests(async (path) => {
    await answers;
    return room([], 1)(path);
  });
  const { host } = showScreen(
    <>
      <ReadsOfScreen />
      {screenTo("invigilation:read")}
    </>,
  );
  const heading = () => host.querySelector("h1")?.textContent;
  await expect.poll(heading).toBe(words.allIsWell);

  const { promise, resolve: answer } = Promise.withResolvers<undefined>();
  answers = promise;
  await vi.advanceTimersByTimeAsync(9_000);
  await drawn();
  expect(heading()).toBe(words.allIsWell);
  await vi.advanceTimersByTimeAsync(1_000);
  await expect.poll(heading).toBe(words.notUpToDate);
  expect(host.textContent).toContain(words.isBehind);
  expect(host.textContent).toContain(words.writingCount(1, 1));

  press(await shownButton(host, ENGLISH.retry));
  await vi.advanceTimersByTimeAsync(1_000);
  await drawn();
  expect(heading()).toBe(words.notUpToDate);
  expect(host.textContent).toContain(ENGLISH.fetching);

  await vi.advanceTimersByTimeAsync(8_000);
  answer(undefined);
  await expect.poll(() => host.textContent).not.toContain(ENGLISH.fetching);
  expect(heading()).toBe(words.notUpToDate);

  await vi.advanceTimersByTimeAsync(2_000);
  await expect.poll(heading).toBe(words.allIsWell);
  expect(host.textContent).not.toContain(words.isBehind);
});

/** platform/staff-interface/invigilation#Invigilation opened while the kernel is away */
test.for([
  ["the room", screenTo("invigilation:read")],
  [
    "a candidate",
    <InvigilatedEntry
      key="entry"
      id="exm_1"
      entry="ent_Ani"
      me={staff(["invigilation:read"])}
    />,
  ],
] as const)(
  "the screen of %s, opened while the kernel is away, says after 8 seconds what holds of the candidates, and shows them by itself once it is back",
  async ([, screen]) => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    onTestFinished(() => {
      vi.useRealTimers();
    });
    const words = EXAMINATIONS.invigilation;
    let isAway = true;
    const away = refused(503, "kernel_unavailable");
    away.headers.set("Retry-After", "1");
    answerRequests((path) =>
      isAway
        ? away.clone()
        : path.endsWith("/ent_Ani/observation")
          ? entry("Ani")
          : path.endsWith("/record")
            ? { happenings: [] }
            : room([], 1)(path),
    );
    const { host } = showScreen(screen);
    await vi.advanceTimersByTimeAsync(7_000);
    await drawn();
    expect(host.textContent).not.toContain(words.isBehind);
    await vi.advanceTimersByTimeAsync(1_000);
    await expect.poll(() => host.textContent).toContain(words.isBehind);

    // Past the 30 seconds after which the reading is given up.
    await vi.advanceTimersByTimeAsync(32_000);
    await drawn();
    expect(host.textContent).toContain(words.isBehind);
    expect(host.textContent).not.toContain(ENGLISH.problems.kernel_unavailable);

    isAway = false;
    await vi.advanceTimersByTimeAsync(4_000);
    await expect.poll(() => host.textContent).not.toContain(words.isBehind);
    expect(host.querySelector("h1")).not.toBeNull();
  },
);

/** An entry on a break since `minutes` ago, with 6 minutes of breaks left. */
function onBreak(name: string, minutes: number): ObservedEntry {
  return {
    ...entry(name),
    state: "admitted",
    attempt: {
      id: "att_1",
      state: "suspended",
      suspension_reason: "break",
      break: {
        started_at: new Date(Date.now() - minutes * 60_000).toISOString(),
        seconds_left: 360,
      },
      break_held: false,
      cut_short: false,
      items_presented: 3,
      items_responded: 2,
      remaining_times: [{ identifier: "test", seconds: 1200 }],
      seconds_left: 1200,
    },
  };
}

/** An entry whose attempt is in `state`, with 20 minutes left. */
function taking(
  name: string,
  state: "in_progress" | "suspended",
  extent?: "entry" | "room" | "examination",
): ObservedEntry {
  return {
    ...entry(name),
    state: "admitted",
    attempt: {
      id: "att_1",
      state,
      break_held: false,
      cut_short: false,
      items_presented: 3,
      items_responded: 2,
      remaining_times: [{ identifier: "test", seconds: 1200 }],
      seconds_left: 1200,
      ...(extent === undefined
        ? {}
        : { suspended_by: { actor: "stf_rina", asked_at: PAUSED, extent } }),
    },
  };
}

test("those of a large examination who are admitted before the connection ends are said to be, beside why", async () => {
  const waiting = Array.from({ length: 1_001 }, (_, place) => ({
    ...entry(`Candidate${String(place)}`),
    state: "waiting" as const,
    waiting_began_at: "2027-01-11T08:10:00Z",
  }));
  const connection = Promise.withResolvers<never>();
  let asked = 0;
  answerRequests((path, body) => {
    if (body !== undefined) {
      asked += 1;
      return asked === 1
        ? { admitted: 1_000, not_admitted: [] }
        : connection.promise;
    }
    return path === "/v1/examinations/exm_1"
      ? PLANETS
      : path.includes("/observation/counts")
        ? counted(1_001)
        : path.includes("standing=waiting")
          ? { data: waiting }
          : { data: [] };
  });
  const { host } = showScreen(
    <Toasts>{screenTo("admission:write", "invigilation:read")}</Toasts>,
  );
  const words = EXAMINATIONS.invigilation;
  const said = () => host.querySelector(".staff-toast")?.textContent;

  press(await shownButton(host, words.admitEveryone(1_001)));
  await expect.poll(said).toBe(words.admittedCount(1_000));
  connection.reject(new TypeError("Failed to fetch"));

  await expect.poll(() => host.textContent).toContain(ENGLISH.unavailable);
  await expect.poll(said).toBe(words.admittedCount(1_000));
  expect(asked).toBe(2);
});

/** platform/staff-interface/invigilation#Room that comes back after a power cut */
test("those who come back to a paused attempt are admitted at one press, each by a request of its own", async () => {
  const waiting = ["Ani", "Budi", "Citra", "Dewi"].map((name) => ({
    // One of them writes on at the computer they had.
    ...taking(name, name === "Dewi" ? "in_progress" : "suspended"),
    state: "waiting" as const,
    waiting_began_at: "2027-01-11T08:10:00Z",
  }));
  const admitted: string[] = [];
  answerRequests((path, body) => {
    const name = /ent_(\w+)\/admission$/.exec(path)?.[1];
    if (name !== undefined) {
      admitted.push(name);
      return name === "Citra" ? refused(409, "entry_not_waiting") : {};
    }
    expect(body).toBeUndefined();
    return path === "/v1/examinations/exm_1"
      ? PLANETS
      : path.includes("/observation/counts")
        ? { ...counted(4, 0), suspended: 0 }
        : path.includes("standing=waiting")
          ? { data: waiting }
          : { data: [] };
  });
  const { host } = showScreen(
    <Toasts>{screenTo("admission:write", "invigilation:read")}</Toasts>,
  );
  const words = EXAMINATIONS.invigilation;
  const together = await shownButton(host, words.admitPaused(3));
  expect(host.textContent).not.toContain(words.admitEveryone(4));
  press(together);
  await expect.poll(() => admitted).toEqual(["Ani", "Budi", "Citra"]);
  await expect.poll(() => host.textContent).toContain(words.admittedCount(2));
  // In the row alone, which says that they are paused too.
  const refusal = ENGLISH.problems.entry_not_waiting;
  expect(host.textContent.split(refusal)).toHaveLength(2);
  const rows = [...host.querySelectorAll("li")].map((row) => row.textContent);
  expect(rows.find((row) => row.includes("Citra"))).toMatch(
    new RegExp(`${words.isPaused}, .*${refusal}`),
  );
  expect(rows.find((row) => row.includes("Dewi"))).not.toContain(
    words.isPaused,
  );
});

/** platform/staff-interface/invigilation#Room resumed while it is admitted */
test.each([false, true])(
  "everyone resumed while the paused are admitted is resumed once they are, the whole examination being paused: %s",
  async (isWhole) => {
    const waiting = ["Ani", "Budi", "Citra"].map((name) => ({
      ...taking(name, "suspended"),
      state: "waiting" as const,
      waiting_began_at: "2027-01-11T08:10:00Z",
    }));
    const sent: string[] = [];
    answerRequests((path) => {
      const name = /(ent_\w+\/admission|resumption)$/.exec(path)?.[1];
      if (name !== undefined) {
        sent.push(name);
        return name === "resumption"
          ? { changed: 4, on_break: 0, still_suspended: 0, not_changed: [] }
          : {};
      }
      return path === "/v1/examinations/exm_1"
        ? { ...PLANETS, covers_every_entry: true }
        : path.includes("/observation/counts")
          ? { ...counted(3, 0), suspended: 4, examination_suspended: isWhole }
          : path.includes("standing=waiting")
            ? { data: waiting }
            : { data: [] };
    });
    const { host } = showScreen(
      <Toasts>
        {screenTo("admission:write", "invigilation:read", "invigilation:write")}
      </Toasts>,
    );
    const words = EXAMINATIONS.invigilation;
    const together = await shownButton(host, words.admitPaused(3));
    const resume = await shownButton(
      host,
      isWhole ? words.resumeWhole : words.resumeEveryone(4),
    );
    press(together);
    press(resume);
    await expect
      .poll(() => sent)
      .toEqual([
        "ent_Ani/admission",
        "ent_Budi/admission",
        "ent_Citra/admission",
        "resumption",
      ]);
  },
);

/** platform/staff-interface/invigilation#Break seen as it starts */
test("a break started while the room is shown is seen within 5 seconds, needs nobody, and is not resumed with everyone", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  let hasBegun = false;
  answerRequests((path) =>
    path === "/v1/examinations/exm_1"
      ? PLANETS
      : path.includes("/observation/counts")
        ? counted(0, hasBegun ? 0 : 1, hasBegun ? 1 : 0)
        : path.endsWith("/observation") && hasBegun
          ? { data: [onBreak("Ani", 0)] }
          : { data: [] },
  );
  const { host } = showScreen(
    screenTo("invigilation:read", "invigilation:write"),
  );
  const words = EXAMINATIONS.invigilation;
  await expect.poll(() => host.textContent).toContain(words.writingCount(1, 1));

  hasBegun = true;
  await vi.advanceTimersByTimeAsync(5000);

  await expect.poll(() => host.textContent).toContain(words.onBreak);
  expect(host.querySelector("h1")?.textContent).toBe(words.allIsWell);
  buttonOf(host, words.wholeRoom).click();
  await expect
    .poll(() => document.body.textContent)
    .toContain(words.pauseEveryone(1));
  expect(document.body.textContent).not.toContain(words.resumeEveryone(1));
});

/** platform/staff-interface/invigilation#Engine that fails for a room */
test("those who wait for an engine that fails need the invigilator, are named with how long, and have no button", async () => {
  const failing = ["Ani", "Budi"].map((name) => {
    const { attempt, ...rest } = taking(name, "in_progress");
    const since = new Date(Date.now() - 4 * 60_000).toISOString();
    return {
      ...rest,
      ...(attempt && { attempt: { ...attempt, cat_engine_failed_at: since } }),
    };
  });
  answerRequests((path) =>
    path === "/v1/examinations/exm_1"
      ? PLANETS
      : path.includes("/observation/counts")
        ? { ...counted(0, 28), awaiting_engine: 2 }
        : path.includes("standing=awaiting_engine")
          ? { data: failing }
          : { data: [] },
  );
  const { host } = showScreen(
    screenTo("invigilation:read", "invigilation:write"),
  );
  const words = EXAMINATIONS.invigilation;
  await expect
    .poll(() => host.querySelector("h1")?.textContent)
    .toBe(words.needYou(2).join(" "));
  const rows = [...host.querySelectorAll(".staff-needs li")];
  expect(rows).toHaveLength(2);
  for (const [index, name] of ["Ani", "Budi"].entries()) {
    expect(rows[index]?.textContent).toContain(name);
    expect(rows[index]?.textContent).toContain(words.awaitsEngine("4 minutes"));
    expect(rows[index]?.querySelector("button")).toBeNull();
  }
  expect(host.textContent).toContain(words.engineFails);
});

/** platform/staff-interface/invigilation#Two cables pulled in a lab */
test("those of whom nothing is heard need the invigilator, say since when, and are held and found with the others", async () => {
  const since = new Date(Date.now() - 4 * 60_000).toISOString();
  const cutOff = ["Ani", "Budi"].map((name) => {
    const { attempt, ...rest } = taking(name, "in_progress");
    return {
      ...rest,
      // The engine fails for one, who could not be told of it.
      ...(attempt && {
        attempt: {
          ...attempt,
          last_heard_at: since,
          ...(name === "Budi" && { cat_engine_failed_at: since }),
        },
      }),
    };
  });
  answerRequests((path) =>
    path === "/v1/examinations/exm_1"
      ? PLANETS
      : path.includes("/observation/counts")
        ? { ...counted(0, 28), cut_off: 2 }
        : path.includes("standing=cut_off")
          ? { data: cutOff }
          : { data: [] },
  );
  const { host } = showScreen(
    screenTo("invigilation:read", "invigilation:write"),
  );
  const words = EXAMINATIONS.invigilation;
  await expect
    .poll(() => host.querySelector("h1")?.textContent)
    .toBe(words.needYou(2).join(" "));
  const rows = [...host.querySelectorAll(".staff-needs li")];
  expect(rows).toHaveLength(2);
  for (const [index, name] of ["Ani", "Budi"].entries()) {
    expect(rows[index]?.textContent).toContain(name);
    expect(rows[index]?.textContent).toContain(
      words.isCutOff(shownClock(since, "en")),
    );
    expect(rows[index]?.querySelector("button")).toBeNull();
  }
  expect(host.textContent).toContain(words.cutOffHelp);
  expect(host.textContent).not.toContain(words.engineFails);
  expect(host.textContent).toContain(words.writingCount(28, 30));

  (await shownButton(host, words.wholeRoom)).click();
  await expect
    .poll(() => document.body.textContent)
    .toContain(words.pauseEveryone(30));
  (await shownButton(host, words.filters.cutOff(2))).click();
  await expect
    .poll(() => host.querySelector(".staff-section:last-of-type")?.textContent)
    .toContain("Ani");
});

/** platform/staff-interface/invigilation#Action whose answer is lost */
test.each([
  {
    what: "a pause of everyone",
    screen: Invigilation,
    pressed: async (host: HTMLElement) => {
      (await shownButton(host, EXAMINATIONS.invigilation.wholeRoom)).click();
      return shownButton(host, EXAMINATIONS.invigilation.pauseEveryone(2));
    },
    seen: EXAMINATIONS.invigilation.allPaused(2),
  },
  {
    what: "a pause of a candidate",
    screen: InvigilatedEntry,
    pressed: async (host: HTMLElement) =>
      shownButton(host, EXAMINATIONS.invigilation.pause),
    seen: "Paused",
  },
  {
    what: "a resumption of the whole examination",
    screen: Invigilation,
    isSuspended: true,
    pressed: async (host: HTMLElement) =>
      shownButton(host, EXAMINATIONS.invigilation.resumeWhole),
    seen: EXAMINATIONS.invigilation.allIsWell,
  },
])(
  "$what whose answer was lost is not said to have failed once it is seen",
  async ({ screen: Screen, isSuspended = false, pressed, seen }) => {
    /** Whether the readings show it yet. */
    let isDone = false;
    answerRequests((path) => {
      if (path.endsWith("/suspension") || path.endsWith("/resumption")) {
        throw new TypeError("Failed to fetch");
      }
      const isHeld = isDone && !isSuspended;
      return path === "/v1/examinations/exm_1"
        ? { ...PLANETS, covers_every_entry: true }
        : path.endsWith("/counts")
          ? {
              ...counted(0, isHeld ? 0 : 2),
              suspended: isHeld ? 2 : 0,
              examination_suspended: isSuspended && !isDone,
            }
          : path.endsWith("/ent_1/observation")
            ? taking("Ani", isHeld ? "suspended" : "in_progress")
            : path.endsWith("/record")
              ? { happenings: [] }
              : { data: [] };
    });
    const { host } = showScreen(
      <Screen
        id="exm_1"
        entry="ent_1"
        me={staff(["invigilation:read", "invigilation:write"])}
        arePhotosHeld={false}
      />,
    );
    const refusal = () => host.querySelector("[role=alert]");
    (await pressed(host)).click();
    await expect.poll(refusal).not.toBeNull();
    expect(host.textContent).not.toContain(seen);

    isDone = true;
    await expect.poll(refusal, { timeout: 4000 }).toBeNull();
    expect(host.textContent).toContain(seen);
  },
);

/**
 * platform/staff-interface/invigilation#Everyone paused beside one who was paused before
 * platform/staff-interface/invigilation#Everyone paused beside one paused who waits
 * platform/staff-interface/invigilation#Everyone paused once each was resumed in a paused examination
 */
test.each<{
  stood: string;
  before: Partial<ObservationCounts>;
  held?: ObservedEntry;
  waits?: ObservedEntry;
  isOffered: boolean;
}>([
  {
    stood: "one paused alone",
    before: { suspended: 1 },
    held: taking("Ani", "suspended", "entry"),
    isOffered: true,
  },
  {
    stood: "one paused with their room",
    before: { suspended: 1 },
    held: taking("Ani", "suspended", "room"),
    isOffered: false,
  },
  {
    stood: "one paused with their room who waits",
    before: { waiting: 1 },
    waits: taking("Ani", "suspended", "room"),
    isOffered: false,
  },
  {
    stood: "one writing who waits",
    before: { waiting: 1 },
    waits: taking("Ani", "in_progress"),
    isOffered: true,
  },
  {
    stood: "a paused examination",
    before: { examination_suspended: true },
    isOffered: false,
  },
  { stood: "one on a break", before: { on_break: 1 }, isOffered: true },
  { stood: "nothing", before: {}, isOffered: true },
])(
  "the pause of everyone beside $stood is offered to be taken back: $isOffered",
  async ({ before, held, waits, isOffered }) => {
    answerRequests((path) =>
      path === "/v1/examinations/exm_1"
        ? PLANETS
        : path.endsWith("/counts")
          ? { ...counted(0, 2), ...before }
          : path.endsWith("/suspension")
            ? { changed: 2, on_break: 0, still_suspended: 0, not_changed: [] }
            : waits && path.includes("standing=waiting")
              ? { data: [{ ...waits, state: "waiting" }] }
              : held && path.includes("standing=suspended")
                ? { data: [held] }
                : { data: [] },
    );
    const words = EXAMINATIONS.invigilation;
    const { host } = showScreen(
      <Toasts>{screenTo("invigilation:read", "invigilation:write")}</Toasts>,
    );
    (await shownButton(host, words.wholeRoom)).click();
    (
      await shownButton(host, words.pauseEveryone(2 + (before.on_break ?? 0)))
    ).click();
    await expect.poll(() => host.textContent).toContain(words.pausedCount(2));
    expect(host.textContent.includes(ENGLISH.undo)).toBe(isOffered);
  },
);

/** platform/staff-interface/invigilation#Everyone paused beside one who was paused before */
test.each([
  { who: "on a break", observed: onBreak("Ani", 4), isOffered: false },
  {
    who: "who writes",
    observed: taking("Ani", "in_progress"),
    isOffered: true,
  },
])(
  "the pause of a candidate $who is offered to be taken back: $isOffered",
  async ({ observed, isOffered }) => {
    answerRequests((path) =>
      path === "/v1/examinations/exm_1"
        ? PLANETS
        : path.endsWith("/record")
          ? { happenings: [] }
          : path.endsWith("/suspension")
            ? {}
            : observed,
    );
    const { host } = showScreen(
      <Toasts>
        <InvigilatedEntry
          id="exm_1"
          entry="ent_Ani"
          me={staff(["invigilation:read", "invigilation:write"])}
        />
      </Toasts>,
    );
    (await shownButton(host, EXAMINATIONS.invigilation.pause)).click();
    await expect
      .poll(() => host.textContent)
      .toContain(EXAMINATIONS.invigilation.pausedOne("Ani"));
    expect(host.textContent.includes(ENGLISH.undo)).toBe(isOffered);
  },
);

/** platform/staff-interface/invigilation#Break that began a moment before the pause */
test.each([{ isHeld: true }, { isHeld: false }])(
  "what takes back the pause of one candidate leaves them paused, and says why, where it took over a break the page had not read: $isHeld",
  async ({ isHeld }) => {
    const sent: string[] = [];
    let observed: object = taking("Ani", "in_progress");
    answerRequests((path) => {
      if (path.endsWith("/suspension")) {
        const paused = taking("Ani", "suspended");
        observed = {
          ...paused,
          attempt: { ...paused.attempt, break_held: isHeld },
        };
        return {};
      }
      if (path.endsWith("/resumption")) {
        sent.push(path);
        return {};
      }
      return path === "/v1/examinations/exm_1"
        ? PLANETS
        : path.endsWith("/record")
          ? { happenings: [] }
          : observed;
    });
    const words = EXAMINATIONS.invigilation;
    const { host } = showScreen(
      <Toasts>
        <InvigilatedEntry
          id="exm_1"
          entry="ent_Ani"
          me={staff(["invigilation:read", "invigilation:write"])}
        />
      </Toasts>,
    );
    (await shownButton(host, words.pause)).click();
    await shownButton(host, words.resume);
    (await shownButton(host, ENGLISH.undo)).click();
    await expect
      .poll(() => host.querySelector(".staff-toast")?.textContent)
      .toBe(isHeld ? words.breakHeld : words.resumedOne("Ani"));
    expect(sent).toHaveLength(isHeld ? 0 : 1);
  },
);

test("one person is not spoken of as everyone where the whole room is paused and resumed", async () => {
  answerRequests((path) =>
    path === "/v1/examinations/exm_1"
      ? PLANETS
      : path.includes("/observation/counts")
        ? { ...counted(0, 1), suspended: 1 }
        : path.endsWith("/resumption")
          ? { changed: 1, on_break: 0, still_suspended: 0, not_changed: [] }
          : path.includes("standing=suspended")
            ? { data: [taking("Ani", "suspended", "entry")] }
            : { data: [] },
  );
  const { host } = showScreen(
    <Toasts>{screenTo("invigilation:read", "invigilation:write")}</Toasts>,
  );
  (await shownButton(host, EXAMINATIONS.invigilation.wholeRoom)).click();
  expect(await shownButton(host, "Pause 1 person")).toBeDefined();
  (await shownButton(host, "Resume 1 person who is paused")).click();
  await expect.poll(() => host.textContent).toContain("1 goes on.");
});

/** platform/staff-interface/invigilation#Everyone resumed after a pause in a break */
test.each([
  { isWhole: false, pressed: "Resume all 4 who are paused" },
  { isWhole: true, pressed: "Resume all 4 who are paused" },
  { isWhole: true, pressed: "Resume for everyone" },
])(
  "$pressed, the whole examination being paused: $isWhole, says how many go on, and how many are on a break again",
  async ({ isWhole, pressed }) => {
    answerRequests((path) =>
      path === "/v1/examinations/exm_1"
        ? { ...PLANETS, covers_every_entry: true }
        : path.includes("/observation/counts")
          ? { ...counted(0), suspended: 4, examination_suspended: isWhole }
          : path.endsWith("/resumption")
            ? { changed: 4, on_break: 1, still_suspended: 0, not_changed: [] }
            : path.includes("standing=suspended")
              ? {
                  data: ["Ani", "Budi", "Citra", "Dewi"].map((name) =>
                    taking(name, "suspended", "room"),
                  ),
                }
              : { data: [] },
    );
    const { host } = showScreen(
      <Toasts>{screenTo("invigilation:read", "invigilation:write")}</Toasts>,
    );
    const words = EXAMINATIONS.invigilation;
    if (pressed !== words.resumeWhole) {
      (await shownButton(host, words.wholeRoom)).click();
    }
    (await shownButton(host, pressed)).click();
    await expect
      .poll(() => host.querySelector(".staff-toast")?.textContent)
      .toBe(
        `${isWhole ? `${words.wholeResumed(undefined)} ` : ""}3 go on. 1 is on a break again.`,
      );
  },
);

/** platform/staff-interface/invigilation#Entry paused during its break */
test.each([{ isHeld: true }, { isHeld: false }])(
  "that resuming one candidate alone ends their break is said beside the control, and describes it, where a pause took one over: $isHeld",
  async ({ isHeld }) => {
    const paused = taking("Ani", "suspended");
    const observed = {
      ...paused,
      attempt: { ...paused.attempt, break_held: isHeld },
    };
    answerRequests((path) =>
      path === "/v1/examinations/exm_1"
        ? PLANETS
        : path.endsWith("/record")
          ? { happenings: [] }
          : path.endsWith("/entries/ent_Ani/observation")
            ? observed
            : path.includes("/observation/counts")
              ? { ...counted(0), suspended: 1 }
              : { data: path.includes("suspended") ? [observed] : [] },
    );
    const words = EXAMINATIONS.invigilation;
    const me = staff(["invigilation:read", "invigilation:write"]);
    const { host, show } = showScreen(
      <InvigilatedEntry id="exm_1" entry="ent_Ani" me={me} />,
    );
    /** What describes the control that resumes them. */
    const described = () =>
      [...host.querySelectorAll("button")]
        .find(({ textContent }) => textContent === words.resume)
        ?.ariaDescribedByElements?.map(({ textContent }) => textContent);
    const said = isHeld ? [words.breakHeld] : [];
    await shownButton(host, words.resume);
    expect(described() ?? []).toEqual(said);
    expect(host.textContent.includes(words.breakHeld)).toBe(isHeld);

    show(screenTo("invigilation:read", "invigilation:write"));
    await expect
      .poll(() => host.querySelector(".staff-needs")?.textContent ?? "")
      .toContain("Ani");
    expect(described() ?? []).toEqual(said);
    expect(host.textContent.includes(words.breakHeld)).toBe(isHeld);
  },
);

/** platform/staff-interface/invigilation#Break ended or held by the invigilator */
test("an entry on a break says how long and what is left, and the invigilator ends the break or holds the candidate", async () => {
  const sent: string[] = [];
  answerRequests((path) => {
    if (path.endsWith("/resumption") || path.endsWith("/suspension")) {
      sent.push(path.split("/").at(-1) ?? "");
      return {};
    }
    return path.endsWith("/observation")
      ? onBreak("Ani", 4)
      : path.endsWith("/record")
        ? { happenings: [] }
        : path.includes("/incidents")
          ? { data: [] }
          : PLANETS;
  });
  const { host } = showScreen(
    <InvigilatedEntry
      id="exm_1"
      entry="ent_Ani"
      me={staff(["invigilation:read", "invigilation:write"])}
    />,
  );
  const words = EXAMINATIONS.invigilation;
  await expect
    .poll(() => host.textContent)
    .toContain("On a break for 4 minutes");
  expect(host.textContent).toContain(words.breaksLeft("0:06:00"));

  (await shownButton(host, words.endBreak)).click();
  await expect.poll(() => sent).toEqual(["resumption"]);
  // A press is left out until the screen has read the answer to the last.
  await expect
    .poll(() => {
      buttonOf(host, words.pause).click();
      return sent;
    })
    .toEqual(["resumption", "suspension"]);
});

/** platform/staff-interface/invigilation#More time before a common end */
test("a candidate's page says when everyone stops beside what pauses them and gives time, and who may change that", async () => {
  const endsAt = "2027-01-11T12:30:00Z";
  let covers = false;
  answerRequests((path) =>
    path.endsWith("/observation")
      ? onBreak("Ani", 4)
      : path.endsWith("/record")
        ? { happenings: [] }
        : path.includes("/incidents")
          ? { data: [] }
          : {
              ...PLANETS,
              covers_every_entry: covers,
              rooms: [{ name: "Lab 2", entries: 20 }],
              ends_at: endsAt,
            },
  );
  const words = EXAMINATIONS.invigilation;
  const said = words.commonEnd(shownAt(endsAt, "en"));
  for (const [room, offered] of [
    ["Lab 2", null],
    [null, "/examinations/exm_1/settings"],
  ] as const) {
    covers = room === null;
    const { host, show } = showScreen(
      <InvigilatedEntry
        id="exm_1"
        entry="ent_Ani"
        me={{
          roles: ["coordinator"],
          scopes: [
            "invigilation:read",
            "invigilation:write",
            "examinations:write",
          ],
          assignments: [{ examination: "exm_1", room }],
        }}
      />,
    );

    await expect.poll(() => host.textContent).toContain(said);
    const links = [...host.querySelectorAll("a")];
    const link = links.find((each) => each.textContent === words.changeEnd);
    expect(link?.getAttribute("href") ?? null).toBe(offered);
    show(null);
  }
});

/** platform/staff-interface/invigilation#More time than the common end leaves */
test("the common end says whose time it cuts short at a candidate, and of how many in the room, and nothing where it cuts none", async () => {
  const words = EXAMINATIONS.invigilation;
  const planets = { ...PLANETS, ends_at: "2027-01-11T12:30:00Z" };
  const end = words.commonEnd(shownAt(planets.ends_at, "en"));
  const writes = onBreak("Ani", 4);
  for (const isCut of [true, false]) {
    answerRequests((path) =>
      path === "/v1/examinations/exm_1"
        ? planets
        : path.includes("/observation/counts")
          ? { ...counted(0, 3), cut_short: isCut ? 1 : 0 }
          : path.endsWith("/ent_Ani/observation")
            ? { ...writes, attempt: { ...writes.attempt, cut_short: isCut } }
            : path.endsWith("/record")
              ? { happenings: [] }
              : { data: [] },
    );
    for (const [screen, whom] of [
      [screenTo("invigilation:read", "invigilation:write"), 1],
      [
        <InvigilatedEntry
          key="ani"
          id="exm_1"
          entry="ent_Ani"
          me={staff(["invigilation:read", "invigilation:write"])}
        />,
        "Ani",
      ],
    ] as const) {
      const { host, show } = showScreen(screen);
      const said = () =>
        [...host.querySelectorAll("p")]
          .map((paragraph) => paragraph.textContent)
          .find((text) => text.startsWith(end));
      await expect
        .poll(said)
        .toBe(isCut ? `${end} ${words.endCuts(whom)}` : end);
      show(null);
    }
  }
});

/** platform/staff-interface/invigilation#Room of many */
test("the room asks for its counts, those who wait, and a page, as many requests for 3,000 as for 30", async () => {
  const fewer = await firstReading(28);
  const more = await firstReading(2_998);

  expect(fewer).toEqual(more);
  expect(fewer).toEqual([
    "/v1/examinations/exm_1",
    "/v1/examinations/exm_1/incidents",
    "/v1/examinations/exm_1/observation",
    "/v1/examinations/exm_1/observation/counts",
    "/v1/examinations/exm_1/observation?standing=waiting",
  ]);
});

/** platform/staff-interface/invigilation#Room kept while a candidate is looked at */
test("the room chosen is still chosen after a look at a candidate, and at another room of the examination no more held", async () => {
  onTestFinished(() => sessionStorage.clear());
  let rooms = [roomWith("Lab 2", 20), roomWith("Lab 3", 20)];
  answerRequests((path) =>
    path === "/v1/examinations/exm_1"
      ? { ...PLANETS, rooms }
      : room([entry("Ani")])(path),
  );
  const invigilation = screenTo("invigilation:read");
  const { host, show } = showScreen(invigilation);
  const chosen = () => host.querySelector("select")?.value;
  await expect.poll(chosen).toBe("");
  choose(host, EXAMINATIONS.invigilation.room, "Lab 2");
  await expect.poll(chosen).toBe("Lab 2");

  show(null);
  show(invigilation);
  await expect.poll(chosen).toBe("Lab 2");

  show(null);
  rooms = [roomWith("Lab 3", 20), roomWith("Lab 4", 20)];
  show(invigilation);
  await expect.poll(chosen).toBe("");
});

/**
 * Answers for an examination in which Ani waits in "Lab 2", since before Budi
 * did in "Lab 3", and with what `ofLab3` gives, if anything, for "Lab 3".
 */
function answerForTwoRooms(ofLab3?: () => unknown): void {
  onTestFinished(() => sessionStorage.clear());
  const ani = { ...entry("Ani"), room: "Lab 2" };
  const budi = {
    ...entry("Budi"),
    room: "Lab 3",
    waiting_began_at: "2027-01-11T08:04:00Z",
  };
  answerRequests((path) =>
    path === "/v1/examinations/exm_1"
      ? {
          ...PLANETS,
          rooms: [
            { name: "Lab 2", entries: 20 },
            { name: "Lab 3", entries: 20 },
          ],
        }
      : path.startsWith("/v1/examinations/exm_1/incidents")
        ? { data: [] }
        : path.includes("Lab+3")
          ? (ofLab3?.() ?? room([budi], 7)(path))
          : room(path.includes("Lab+2") ? [ani] : [ani, budi], 12)(path),
  );
}

/** The screen of an invigilator who may do what one may. */
const INVIGILATION = screenTo(
  "invigilation:read",
  "invigilation:write",
  "admission:write",
);

/** platform/staff-interface/accessibility#Ten rooms */
test("the rooms to look at stand by their names, a number in one by its value", async () => {
  answerRequests((path) =>
    path === "/v1/examinations/exm_1"
      ? {
          ...PLANETS,
          rooms: ["Lab 1", "Lab 10", "Lab 2"].map((name) => ({
            name,
            entries: 20,
          })),
        }
      : room([])(path),
  );
  const { host } = showScreen(INVIGILATION);
  await expect
    .poll(() => [...host.querySelectorAll("option")].map(({ value }) => value))
    .toEqual(["", "Lab 1", "Lab 2", "Lab 10"]);
});

/** platform/staff-interface/invigilation#Room chosen on a slow connection */
test("nothing is done with the room before while the one chosen is awaited, and nothing of it stays once that is refused", async () => {
  const lab3 = heldAnswer();
  answerForTwoRooms(() => lab3.answer.then((answer) => answer.clone()));
  const { host } = showScreen(INVIGILATION);
  const words = EXAMINATIONS.invigilation;
  await shownButton(host, words.wholeRoom);
  choose(host, words.room, "Lab 2");
  await expect.poll(() => host.textContent).not.toContain("Budi");

  choose(host, words.room, "Lab 3");
  await expect
    .poll(() => host.querySelector("h1")?.textContent)
    .toBe(words.title);
  const admission = () =>
    host.querySelector(`[aria-label^="${words.admit} Ani"]`);
  expect(admission()?.closest("[inert]")).not.toBeNull();
  expect(host.textContent).not.toContain(words.wholeRoom);

  await lab3.give(
    { status: 503, code: "temporarily_unavailable", detail: "busy" },
    { status: 503, headers: { "Content-Type": "application/problem+json" } },
  );
  await expect.poll(admission).toBeNull();
  expect(host.textContent).toContain(EXAMINATIONS.invigilation.isBehind);

  choose(host, words.room, "");
  await expect.poll(admission).not.toBeNull();
});

/** platform/staff-interface/invigilation#Every room chosen again */
test("who has waited in another room stands where they waited, and is not said to have come", async () => {
  answerForTwoRooms();
  const { host } = showScreen(INVIGILATION);
  const words = EXAMINATIONS.invigilation;
  const queue = () =>
    [...host.querySelectorAll(".staff-needs a")].map(
      ({ textContent }) => textContent,
    );
  const said = () =>
    [...host.querySelectorAll("[role=status]")].map(
      ({ textContent }) => textContent,
    );
  await expect.poll(queue).toEqual(["Ani", "Budi"]);
  choose(host, words.room, "Lab 3");
  await expect.poll(queue).toEqual(["Budi"]);

  choose(host, words.room, "");
  await expect.poll(queue).toEqual(["Ani", "Budi"]);
  expect(said().join(" ")).not.toContain("Ani");
});

/** platform/staff-interface/loading#Nobody stands so */
test("a list of nobody says that somebody is not found only of a search", async () => {
  answerRequests((path) =>
    path.endsWith("/start-code") ? {} : room([], 12)(path),
  );
  const { host } = showScreen(
    <Everyone id="exm_1" room={undefined} counts={counted(0, 12)} />,
  );
  await expect
    .poll(() => host.textContent)
    .toContain(EXAMINATIONS.examinations.nobody);
  expect(host.textContent).not.toContain(EXAMINATIONS.examinations.nobodyFound);

  await userEvent.type(
    page.getByLabelText(EXAMINATIONS.examinations.findPerson),
    "Ani",
  );
  await expect
    .poll(() => host.textContent)
    .toContain(EXAMINATIONS.examinations.nobodyFound);
});

/** platform/staff-interface/invigilation#Everyone resumed beside one paused alone */
test("a resumption of everyone says how many stay paused, and their rows by whom, when, and with whom", async () => {
  const held = [
    taking("Ani", "suspended", "entry"),
    taking("Budi", "suspended", "room"),
  ];
  answerRequests((path) =>
    path === "/v1/examinations/exm_1"
      ? { ...PLANETS, covers_every_entry: true }
      : path.endsWith("/counts")
        ? { ...counted(0, 1), suspended: 2, examination_suspended: true }
        : path.endsWith("/resumption")
          ? { changed: 1, on_break: 0, still_suspended: 2, not_changed: [] }
          : path.includes("standing=suspended")
            ? { data: held }
            : { data: [] },
  );
  const words = EXAMINATIONS.invigilation;
  const { host } = showScreen(
    <Toasts>{screenTo("invigilation:read", "invigilation:write")}</Toasts>,
  );
  (await shownButton(host, words.resumeWhole)).click();
  await expect
    .poll(() => host.querySelector(".staff-toast")?.textContent)
    .toBe(
      `${words.wholeResumed(undefined)} 1 goes on. ${words.stillPaused(2)}`,
    );
  const at = shownClock(PAUSED, "en");
  expect(host.textContent).toContain(`paused alone at ${at} (A colleague)`);
  expect(host.textContent).toContain(
    `paused with their room at ${at} (A colleague)`,
  );
});

/** platform/staff-interface/invigilation#Everyone resumed once more by a colleague */
test.each([
  {
    what: "everyone is paused as a whole",
    extents: ["entry", "examination"],
    isWhole: true,
    leaves: true,
  },
  {
    what: "one is paused with the room",
    extents: ["entry", "room"],
    isWhole: false,
    leaves: true,
  },
] as const)(
  "a resumption of everyone asks for those paused alone to stay so where $what",
  async ({ extents, isWhole }) => {
    const sent: unknown[] = [];
    answerRequests((path, body) => {
      if (path.endsWith("/resumption")) {
        sent.push(body === undefined ? undefined : JSON.parse(body));
        return { changed: 1, on_break: 0, still_suspended: 1, not_changed: [] };
      }
      return path === "/v1/examinations/exm_1"
        ? { ...PLANETS, covers_every_entry: true }
        : path.endsWith("/counts")
          ? { ...counted(0, 0), suspended: 2, examination_suspended: isWhole }
          : path.includes("standing=suspended")
            ? {
                data: extents.map((extent, place) =>
                  taking(["Ani", "Budi"][place] ?? "", "suspended", extent),
                ),
              }
            : { data: [] };
    });
    const words = EXAMINATIONS.invigilation;
    const { host } = showScreen(
      <Toasts>{screenTo("invigilation:read", "invigilation:write")}</Toasts>,
    );
    const button = isWhole ? words.resumeWhole : words.resumeEveryone(2);
    (await shownButton(host, button)).click();

    await expect.poll(() => sent).toEqual([{ leave_narrower: true }]);
  },
);

/**
 * The screen of an examination whose every attempt is paused, each with as
 * many as `extents` says at first, but for one on a break of their own, and
 * what it asks for.
 */
async function everyonePaused(
  ...extents: readonly ("entry" | "room" | "break")[]
) {
  const asked: string[] = [];
  const names = ["Ani", "Budi", "Citra"];
  let now = extents;
  answerRequests((path, body) => {
    if (path.endsWith("/resumption")) {
      asked.push(`${path} ${body ?? ""}`);
      const breaks = extents.filter((extent) => extent === "break");
      return {
        changed: 2,
        on_break: breaks.length,
        still_suspended: 0,
        not_changed: [],
      };
    }
    return path === "/v1/examinations/exm_1"
      ? {
          ...PLANETS,
          covers_every_entry: true,
          rooms: [roomWith("Lab 1", 4), roomWith("Lab 2", 1)],
        }
      : path.includes("/counts")
        ? { ...counted(0), suspended: now.length }
        : path.includes("standing=suspended")
          ? {
              data: [
                ...now.map((extent, place) => {
                  const paused = taking(
                    names[place] ?? "",
                    "suspended",
                    extent === "break" ? "entry" : extent,
                  );
                  return extent === "break" && paused.attempt !== undefined
                    ? {
                        ...paused,
                        attempt: { ...paused.attempt, break_held: true },
                      }
                    : paused;
                }),
                onBreak("Dewi", 2),
              ],
            }
          : { data: [] };
  });
  const words = EXAMINATIONS.invigilation;
  const { host } = showScreen(
    <Toasts>{screenTo("invigilation:read", "invigilation:write")}</Toasts>,
  );
  const button = await shownButton(host, words.resumeEveryone(extents.length));
  return {
    asked,
    button,
    host,
    /** Has the platform answer from now on that `those` are paused. */
    change: (...those: readonly ("entry" | "room")[]) => {
      now = those;
    },
    /** The button once the screen has read how many are paused. */
    readAgain: () => {
      document.dispatchEvent(new Event("visibilitychange"));
      return shownButton(host, words.resumeEveryone(now.length));
    },
    said: () => host.querySelector(".staff-toast")?.textContent,
  };
}

/** What the screen asks for, to resume the entries of `names` alone. */
const resumed = (...names: readonly string[]) =>
  `/v1/examinations/exm_1/resumption ${JSON.stringify({ entries: names.map((name) => entry(name).id) })}`;

/** platform/staff-interface/invigilation#Room paused as those paused alone are resumed */
test.each(["", "Lab 1"])(
  "those shown as paused alone are resumed by one request, and nobody who was paused since: %j",
  async (room) => {
    onTestFinished(() => sessionStorage.clear());
    const { asked, change, host, readAgain, said } = await everyonePaused(
      "entry",
      "entry",
    );
    choose(host, EXAMINATIONS.invigilation.room, room);
    const button = await readAgain();
    change("entry", "entry", "room");
    button.click();

    await expect.poll(said).toBe("2 go on.");
    expect(asked).toEqual([resumed("Ani", "Budi")]);
  },
);

/** platform/staff-interface/invigilation#Last of those paused with others gone */
test("those paused alone are resumed once nobody is paused with others any more", async () => {
  const { asked, change, readAgain, said } = await everyonePaused(
    "entry",
    "entry",
    "room",
  );
  change("entry", "entry");
  (await readAgain()).click();

  await expect.poll(said).toBe("2 go on.");
  expect(asked).toEqual([resumed("Ani", "Budi")]);
});

/** platform/staff-interface/invigilation#Everyone resumed beside one paused alone in a break */
test("a break that the pause of one alone took over is said to be given back", async () => {
  const { asked, button, said } = await everyonePaused("entry", "break");
  button.click();

  await expect.poll(said).toBe("1 goes on. 1 is on a break again.");
  expect(asked).toEqual([resumed("Ani", "Budi")]);
});

/** platform/staff-interface/invigilation#Room paused beside one admitted */
test("the pause of a room says how many who are admitted can still start", async () => {
  answerRequests((path) =>
    path === "/v1/examinations/exm_1"
      ? PLANETS
      : path.endsWith("/counts")
        ? { ...counted(0, 2), not_started: 2 }
        : path.endsWith("/suspension")
          ? { changed: 2, on_break: 0, still_suspended: 0, not_changed: [] }
          : { data: [] },
  );
  const words = EXAMINATIONS.invigilation;
  const { host } = showScreen(
    <Toasts>{screenTo("invigilation:read", "invigilation:write")}</Toasts>,
  );
  (await shownButton(host, words.wholeRoom)).click();
  (await shownButton(host, words.pauseEveryone(2))).click();
  await expect
    .poll(() => host.querySelector(".staff-toast")?.textContent)
    .toContain(`${words.pausedCount(2)} ${words.mayStillStart(2)}`);
});

/** platform/staff-interface/actions#Examination closed after a pause */
test.each([{ isHeld: false }, { isHeld: true }])(
  "the pause of everyone is taken back no longer once the examination is over, the pointer being on the notice: $isHeld",
  async ({ isHeld }) => {
    let state = "published";
    answerRequests((path) =>
      path === "/v1/examinations/exm_1"
        ? { ...PLANETS, state }
        : path.endsWith("/counts")
          ? counted(0, 2)
          : path.endsWith("/suspension")
            ? { changed: 2, on_break: 0, still_suspended: 0, not_changed: [] }
            : { data: [] },
    );
    const words = EXAMINATIONS.invigilation;
    const { host } = showScreen(
      <Toasts>{screenTo("invigilation:read", "invigilation:write")}</Toasts>,
    );
    (await shownButton(host, words.wholeRoom)).click();
    (await shownButton(host, words.pauseEveryone(2))).click();
    const undo = page.getByRole("button", { name: ENGLISH.undo });
    await expect.element(undo).toBeVisible();
    if (isHeld) {
      await undo.hover();
    }
    const paused = performance.now();

    state = "closed";
    document.dispatchEvent(new Event("visibilitychange"));
    await expect.poll(() => host.textContent).toContain(words.notOpen.closed);

    await expect.element(undo).not.toBeInTheDocument();
    const said = host.querySelector(".staff-toast")?.textContent;
    expect(said).toBe(isHeld ? words.pausedCount(2) : "");
    // By itself it goes after 6 seconds.
    expect(performance.now() - paused).toBeLessThan(5000);
  },
);

/** platform/staff-interface/actions#Paused candidate whose attempt ends */
test("the pause of one candidate is taken back no longer once their attempt is over", async () => {
  let observed: object = taking("Ani", "in_progress");
  answerRequests((path) =>
    path === "/v1/examinations/exm_1"
      ? PLANETS
      : path.endsWith("/record")
        ? { happenings: [] }
        : path.endsWith("/suspension")
          ? {}
          : observed,
  );
  const words = EXAMINATIONS.invigilation;
  const { host } = showScreen(
    <Toasts>
      <InvigilatedEntry
        id="exm_1"
        entry="ent_Ani"
        me={staff(["invigilation:read", "invigilation:write"])}
      />
    </Toasts>,
  );
  (await shownButton(host, words.pause)).click();
  const undo = page.getByRole("button", { name: ENGLISH.undo });
  await undo.hover();

  observed = { ...entry("Ani"), state: "completed" };
  document.dispatchEvent(new Event("visibilitychange"));
  await expect.element(undo).not.toBeInTheDocument();
  const said = host.querySelector(".staff-toast")?.textContent;
  expect(said).toBe(words.pausedOne("Ani"));
});

/** platform/staff-interface/actions#Incident recorded after the close */
test("an incident recorded after the close is still said to be recorded on the screen of the examination", async () => {
  answerRequests((path) =>
    path === "/v1/examinations/exm_1"
      ? { ...PLANETS, state: "closed" }
      : path.endsWith("/counts")
        ? counted(0, 0)
        : { data: [] },
  );
  const words = EXAMINATIONS.incidents;
  function Recording(): ReactNode {
    const [isRecorded, setIsRecorded] = useState(false);
    return isRecorded ? (
      screenTo("invigilation:read", "invigilation:write")
    ) : (
      <IncidentForm
        path="/v1/examinations/exm_1"
        onRecorded={() => setIsRecorded(true)}
      />
    );
  }
  const { host } = showScreen(
    <Toasts>
      <Recording />
    </Toasts>,
  );
  await page.getByLabelText(words.text).fill("The light failed.");
  (await shownButton(host, words.record)).click();

  await expect
    .poll(() => host.textContent)
    .toContain(EXAMINATIONS.invigilation.notOpen.closed);
  await drawn();
  expect(host.querySelector(".staff-toast")?.textContent).toBe(words.recorded);
});

/** platform/staff-interface/invigilation#Candidate kept paused */
test.each([
  { extent: "entry", isOffered: false },
  { extent: "room", isOffered: true },
  { extent: "examination", isOffered: true },
] as const)(
  "one paused with $extent can be kept paused by themselves: $isOffered",
  async ({ extent, isOffered }) => {
    const sent: string[] = [];
    answerRequests((path) => {
      if (path.endsWith("/suspension")) {
        sent.push(path);
        return {};
      }
      return path.endsWith("/observation")
        ? taking("Ani", "suspended", extent)
        : path.endsWith("/record")
          ? { happenings: [] }
          : PLANETS;
    });
    const words = EXAMINATIONS.invigilation;
    const { host } = showScreen(
      <Toasts>
        <InvigilatedEntry
          id="exm_1"
          entry="ent_Ani"
          me={staff(["invigilation:read", "invigilation:write"])}
        />
      </Toasts>,
    );
    await shownButton(host, words.resume);
    expect(host.textContent.includes(words.keepPaused)).toBe(isOffered);
    if (isOffered) {
      (await shownButton(host, words.keepPaused)).click();
      await expect
        .poll(() => host.textContent)
        .toContain(words.keptPaused("Ani"));
      expect(sent).toHaveLength(1);
    }
  },
);

/** platform/staff-interface/invigilation#Candidate paused, found by name */
test("a candidate who is paused is said to be so among everyone, in the place of the time left", async () => {
  answerRequests(() => ({ data: [taking("Ani", "suspended")] }));
  const { host } = showScreen(
    <Everyone id="exm_1" room={undefined} counts={counted(0, 1)} />,
  );
  await expect.poll(() => host.textContent).toContain("Paused");
  expect(host.textContent).not.toContain("0:20:00");
});

/** platform/staff-interface/actions#Whole room opened by a key pressed twice */
test("Enter pressed twice at once on what acts on the whole room, or gives one candidate more time, only opens it", async () => {
  const sent: string[] = [];
  answerRequests((path, body) => {
    if (body !== undefined || path.endsWith("/suspension")) {
      sent.push(path);
      return { changed: 2, on_break: 0, still_suspended: 0, not_changed: [] };
    }
    return path === "/v1/examinations/exm_1"
      ? PLANETS
      : path.endsWith("/observation")
        ? taking("Ani", "in_progress")
        : path.endsWith("/record")
          ? { happenings: [] }
          : path.includes("/incidents")
            ? { data: [] }
            : room([], 2)(path);
  });
  const words = EXAMINATIONS.invigilation;
  const scopes = ["invigilation:read", "invigilation:write"] as const;
  const screens = [
    {
      shown: (
        <Invigilation id="exm_1" me={staff(scopes)} arePhotosHeld={false} />
      ),
      opener: words.wholeRoom,
      first: words.pauseEveryone(2),
    },
    {
      shown: <InvigilatedEntry id="exm_1" entry="ent_Ani" me={staff(scopes)} />,
      opener: words.moreTime,
      first: words.giveMinutes("5 minutes"),
    },
  ];
  for (const { shown, opener, first } of screens) {
    const { host, show } = showScreen(shown);
    (await shownButton(host, opener)).focus();
    const start = performance.now();
    pressEnterAt(start);
    await expect.poll(() => document.activeElement?.textContent).toBe(first);
    pressEnterAt(start);
    await drawn();
    expect(document.activeElement?.textContent).toBe(first);
    show(null);
  }
  expect(sent).toEqual([]);
});

/** platform/staff-interface/actions#Pause pressed twice */
test("the second press of two on Pause does not resume the candidate", async () => {
  const sent: string[] = [];
  let observed = taking("Ani", "in_progress");
  answerRequests((path) => {
    if (path.endsWith("/resumption") || path.endsWith("/suspension")) {
      sent.push(path.split("/").at(-1) ?? "");
      observed = taking("Ani", "suspended");
      return {};
    }
    return path.endsWith("/observation")
      ? observed
      : path.endsWith("/record")
        ? { happenings: [] }
        : PLANETS;
  });
  const { host } = showScreen(
    <InvigilatedEntry
      id="exm_1"
      entry="ent_Ani"
      me={staff(["invigilation:read", "invigilation:write"])}
    />,
  );
  const words = EXAMINATIONS.invigilation;
  press(await shownButton(host, words.pause));
  const resume = await shownButton(host, words.resume);
  press(resume);
  await drawn();
  expect(sent).toEqual(["suspension"]);
  settle();
  await expect
    .poll(() => {
      press(resume);
      return sent;
    })
    .toEqual(["suspension", "resumption"]);
});

test("the page of a paused candidate who waits at another computer fills one button, to admit them", async () => {
  answerRequests((path) =>
    path.endsWith("/observation")
      ? { ...taking("Ani", "suspended"), state: "waiting" }
      : path.endsWith("/record")
        ? { happenings: [] }
        : PLANETS,
  );
  const { host } = showScreen(
    <InvigilatedEntry
      id="exm_1"
      entry="ent_Ani"
      me={staff(["invigilation:write", "admission:write"])}
    />,
  );
  const words = EXAMINATIONS.invigilation;
  await shownButton(host, words.resume);
  expect(
    [...host.querySelectorAll('[data-variant="primary"]')].map(
      ({ textContent }) => textContent,
    ),
  ).toEqual([words.admit]);
});
