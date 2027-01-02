import type {
  ExaminationInFull,
  StaffMember,
  UpdateExamination,
} from "@provatia/platform-client";
import { page, userEvent } from "vitest/browser";
import { expect, onTestFinished, test, vi } from "vitest";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import type { Reach } from "../../../../src/screens/examinations/reach.ts";
import { RoomsScreen } from "../../../../src/screens/examinations/rooms/list.tsx";
import { RoomScreen } from "../../../../src/screens/examinations/rooms/room.tsx";
import { TimesOfRooms } from "../../../../src/screens/examinations/rooms/several.tsx";
import { Toasts } from "../../../../src/toast.tsx";
import {
  answerRequests,
  drawn,
  heldAnswer,
  showScreen,
} from "../../../support.tsx";
import { DRAFT, refusal, roomWith } from "./support.ts";

const WORDS = EXAMINATIONS.rooms;

/** 16 January 2027 at `hour`:`minute`, on the clock of this browser. */
function at(hour: number, minute = 0): string {
  return new Date(2027, 0, 16, hour, minute)
    .toISOString()
    .replace(".000Z", "Z");
}

/** Has the test run at `hour` of that day. */
function runAt(hour: number): void {
  vi.useFakeTimers({ toFake: ["Date"], now: new Date(at(hour)) });
  onTestFinished(() => {
    vi.useRealTimers();
  });
}

/** An active staff member of the role `role`, assigned to `room`. */
function member(name: string, role: string, room: string | null): StaffMember {
  return {
    id: `stf_${name}`,
    display_name: name,
    active: true,
    roles: [role],
    assignments: [{ examination: "exm_1", room }],
  } as unknown as StaffMember;
}

const MARS: ExaminationInFull = {
  ...DRAFT,
  id: "exm_1",
  title: "Mars",
  state: "published",
  opens_at: at(8),
  closes_at: at(17),
  maximum_seconds: 6_000,
  entries: 340,
  rooms: [
    roomWith("Bandung 2", 158, { opens_at: at(13), closes_at: at(13, 30) }),
    roomWith("Bandung 1", 180, { opens_at: at(8), closes_at: at(8, 30) }),
  ],
  without_room: { entries: 2, without_attempt: 2 },
};

const ADMINISTRATOR: Reach = {
  assignments: [],
  roles: ["administrator"],
  scopes: ["examinations:write"],
};

/** The changes the screen asked for, each with its path and its body. */
type Changes = (readonly [string, unknown])[];

/** `examination` as the platform answers the change `rooms` of its rooms. */
function withRooms(
  examination: ExaminationInFull,
  rooms: NonNullable<UpdateExamination["rooms"]>,
): ExaminationInFull {
  return {
    ...examination,
    rooms: rooms.map(
      ({ name, opens_at: opens, closes_at: closes, renamed_from: former }) => {
        const { entries = 0, without_attempt = 0 } =
          examination.rooms.find((room) => room.name === (former ?? name)) ??
          {};
        const hours =
          opens == null || closes == null
            ? {}
            : { opens_at: opens, closes_at: closes };
        return { name, ...hours, entries, without_attempt };
      },
    ),
  };
}

/**
 * Answers for the examination `examination`, which takes its changes, and for
 * the staff `members`, the first change of whom is refused where `isBusy`;
 * returns the changes asked for.
 */
function answerFor(
  examination: ExaminationInFull,
  members: readonly StaffMember[],
  isBusy = false,
): Changes {
  const changes: Changes = [];
  let held = examination;
  let isRefused = isBusy;
  answerRequests((path, body) => {
    if (body !== undefined) {
      changes.push([path, JSON.parse(body)]);
      if (isRefused && path.includes("/staff-members/")) {
        isRefused = false;
        return Response.json(...refusal(503, "service_unavailable"));
      }
      const { rooms } = JSON.parse(body) as UpdateExamination;
      held = rooms === undefined ? held : withRooms(held, rooms);
    }
    const one = members.find(({ id }) => path.endsWith(id));
    return path.includes("/examinations/") ? held : (one ?? { data: members });
  });
  return changes;
}

/** The text of each row of `host`. */
function rows(host: HTMLElement): readonly (string | null)[] {
  return [...host.querySelectorAll("li")].map((row) => row.textContent);
}

/** Enters `hour` and `minute` in the field `label`. */
async function enterTime(
  label: string,
  hour: string,
  minute: string,
): Promise<void> {
  const field = page.getByRole("group", { name: label });
  for (const [part, text] of [
    [ENGLISH.time.parts.day, "16"],
    [ENGLISH.time.parts.month, "01"],
    [ENGLISH.time.parts.year, "2027"],
    [ENGLISH.time.parts.hour, hour],
    [ENGLISH.time.parts.minute, minute],
  ] as const) {
    await userEvent.fill(field.getByLabelText(part), text);
  }
}

/** platform/staff-interface/examinations#Rooms of two sessions */
test("the rooms stand in the order they open, each with its candidates, its hours, and its staff", async () => {
  answerFor(MARS, [
    member("Ani", "invigilator", "Bandung 1"),
    member("Citra", "marker", "Bandung 2"),
    { ...member("Dewi", "invigilator", "Bandung 2"), active: false },
    {
      ...member("Eka", "invigilator", null),
      assignments: [{ examination: "exm_2", room: "Bandung 2" }],
    },
  ]);
  const { host } = showScreen(<RoomsScreen id="exm_1" me={ADMINISTRATOR} />);
  await expect
    .poll(() => rows(host))
    .toEqual([
      "Bandung 1180 candidates, watched over by Ani08:00 – 08:30",
      "Bandung 2158 candidates, no invigilator of its own yet13:00 – 13:30",
    ]);
  expect(
    [...host.querySelectorAll("mark")].map((mark) => mark.textContent),
  ).toEqual([WORDS.withoutRoom(2), WORDS.unwatched]);
  expect(host.querySelector("h2")?.textContent).toBe("2 rooms, 338 candidates");
});

/** platform/staff-interface/accessibility#Staff to choose from */
test("whoever may watch over a room is offered, and named beside it, by their names", async () => {
  answerFor(
    MARS,
    ["Joko", "Citra", "Ani"].map((name) =>
      member(name, "invigilator", "Bandung 1"),
    ),
  );
  const { host, show } = showScreen(
    <RoomsScreen id="exm_1" me={ADMINISTRATOR} />,
  );
  await expect
    .poll(() => host.textContent)
    .toContain("watched over by Ani, Citra, and Joko");
  show(<RoomScreen id="exm_1" name="Bandung 1" me={ADMINISTRATOR} />);
  await expect
    .poll(() =>
      [...host.querySelectorAll("[type=checkbox]")].map(
        (box) => (box as HTMLInputElement).labels?.[0]?.textContent,
      ),
    )
    .toEqual(["Ani", "Citra", "Joko"]);
});

/** platform/staff-interface/examinations#Rooms of who created the examination */
test("whoever is assigned to every room is named once, and leaves a room without an invigilator of its own", async () => {
  answerFor(MARS, [
    member("Ani", "invigilator", "Bandung 1"),
    member("Citra", "coordinator", null),
  ]);
  const { host } = showScreen(<RoomsScreen id="exm_1" me={ADMINISTRATOR} />);
  await expect
    .poll(() => rows(host))
    .toEqual([
      "Bandung 1180 candidates, watched over by Ani08:00 – 08:30",
      "Bandung 2158 candidates, no invigilator of its own yet13:00 – 13:30",
    ]);
  expect(
    [...host.querySelectorAll("p")].filter(
      (paragraph) => paragraph.textContent === WORDS.watchEverywhere("Citra"),
    ),
  ).toHaveLength(1);
});

/** platform/staff-interface/loading#List of examinations that is not read */
test("a room is not said to be without staff while the staff are not read", async () => {
  const [body, init] = refusal(503, "temporarily_unavailable");
  answerRequests((path) =>
    path.includes("/examinations/") ? MARS : Response.json(body, init),
  );
  const { host } = showScreen(<RoomsScreen id="exm_1" me={ADMINISTRATOR} />);
  await expect.poll(() => host.querySelector("[role=alert]")).not.toBeNull();
  expect(rows(host)).toEqual([]);
  expect(host.textContent).not.toContain(WORDS.unwatched);
});

/** platform/staff-interface/examinations#Session moved to the afternoon */
test("a room's page says when its last candidate finishes, and which slips are out of date once its hours are changed", async () => {
  const changes = answerFor(MARS, []);
  const { host } = showScreen(
    <Toasts>
      <RoomScreen id="exm_1" name="Bandung 1" me={ADMINISTRATOR} />
    </Toasts>,
  );
  await expect
    .poll(() => host.textContent)
    .toMatch(/100 minutes, so the last one finishes .+ at 10:10\./);

  // Without its hour the time names no instant to count from.
  await userEvent.fill(
    page
      .getByRole("group", { name: WORDS.closes })
      .getByLabelText(ENGLISH.time.parts.hour),
    "",
  );
  await enterTime(WORDS.opens, "14", "00");
  await enterTime(WORDS.closes, "14", "30");
  expect(host.textContent).toMatch(/finishes .+ at 16:10\./);
  await userEvent.click(page.getByRole("button", { name: ENGLISH.save }));

  await expect
    .poll(() => host.textContent)
    .toContain(WORDS.printedBefore("08:00 – 08:30"));
  expect(changes).toEqual([
    [
      "/v1/examinations/exm_1",
      {
        rooms: [
          { name: "Bandung 2", opens_at: at(13), closes_at: at(13, 30) },
          { name: "Bandung 1", opens_at: at(14), closes_at: at(14, 30) },
        ],
      },
    ],
  ]);
  const again = page.getByRole("link", { name: WORDS.printAgain(180) });
  expect(again.element().getAttribute("href")).toBe(
    "/examinations/exm_1/access-codes?room=Bandung+1",
  );
});

/** A test of one hour, and a candidate of "Siang" who has twice the time. */
const TWICE: ExaminationInFull = {
  ...MARS,
  maximum_seconds: 3_600,
  longer_times: [{ room: "Siang", maximum_seconds: 7_200 }],
  rooms: [
    roomWith("Pagi", 20, { opens_at: at(8), closes_at: at(10) }),
    roomWith("Siang", 20, { opens_at: at(13), closes_at: at(15) }),
  ],
};

/** platform/staff-interface/examinations#Session of a candidate with twice the time */
test("a room in which somebody may take longer says until when, and no other does", async () => {
  runAt(7);
  answerFor(TWICE, []);
  const longer = WORDS.takesLonger("17:00");
  const { host, show } = showScreen(
    <RoomsScreen id="exm_1" me={ADMINISTRATOR} />,
  );
  await expect
    .poll(() => rows(host)[1])
    .toContain(`${WORDS.unwatched}${longer}`);
  expect(host.textContent.split(longer)).toHaveLength(2);

  show(<RoomScreen id="exm_1" name="Siang" me={ADMINISTRATOR} />);
  await expect
    .poll(() => host.textContent)
    .toContain(`${WORDS.takes("1 hour")} ${longer} ${WORDS.asExamination}`);
  expect(host.querySelector("mark")).toBeNull();
});

/** platform/staff-interface/examinations#End for everyone before the longer time is over */
test("a room in which somebody may take longer says that everyone stops before, until its hours leave them their time", async () => {
  runAt(7);
  answerFor({ ...TWICE, ends_at: at(16, 30) }, []);
  const stops = EXAMINATIONS.examinations.everyoneStops("at 16:30");
  const { host, show } = showScreen(
    <RoomsScreen id="exm_1" me={ADMINISTRATOR} />,
  );
  const marked = () =>
    [...host.querySelectorAll("mark")].map((mark) => mark.textContent);
  await expect
    .poll(() => rows(host)[1])
    .toContain(`${WORDS.takesLonger("17:00")} ${stops}`);
  expect(marked()).toContain(stops);

  show(<RoomScreen id="exm_1" name="Siang" me={ADMINISTRATOR} />);
  await expect.poll(marked).toEqual([stops]);
  await enterTime(WORDS.closes, "14", "30");
  expect(host.textContent).toContain(
    `${WORDS.takesLonger("16:30")} ${WORDS.asExamination}`,
  );
});

const STOPS = EXAMINATIONS.examinations.everyoneStops("at 10:30");

/** platform/staff-interface/examinations#Room of parts on the clock */
test.each<[string, ExaminationInFull, readonly string[]]>([
  [
    "nothing limits somebody in it",
    { ...TWICE, longer_times: [{ room: "Pagi" }] },
    [WORDS.takes("1 hour"), WORDS.takesAnyTime],
  ],
  [
    "everyone stops before the test is over",
    { ...TWICE, ends_at: at(10, 30) },
    [WORDS.takes("1 hour"), STOPS],
  ],
  [
    "only the end for everyone limits the test",
    { ...DRAFT, rooms: TWICE.rooms, ends_at: at(10, 30) },
    [STOPS],
  ],
  [
    "a schedule ends the parts of the test",
    {
      ...TWICE,
      part_schedule: [{ test_part: "P1", opens_at: at(8), closes_at: at(9) }],
    },
    [],
  ],
])(
  "the page of a room says when its last candidate finishes where %s",
  async (_, examination, said) => {
    runAt(7);
    answerFor(examination, []);
    const { host } = showScreen(
      <RoomScreen id="exm_1" name="Pagi" me={ADMINISTRATOR} />,
    );
    await expect
      .poll(
        () =>
          [...host.querySelectorAll("p")].find((each) =>
            each.textContent.endsWith(WORDS.asExamination),
          )?.textContent,
      )
      .toBe([...said, WORDS.asExamination].join(" "));
  },
);

/** platform/staff-interface/examinations#Invigilator assigned on the page of a room */
test("whoever is ticked on a room's page is assigned to it, and keeps every other assignment, one given since the page was read included", async () => {
  const joko: StaffMember = {
    ...member("Joko", "invigilator", null),
    assignments: [{ examination: "exm_2", room: "Lab 3" }],
  };
  const members = [
    joko,
    member("Ani", "invigilator", "Bandung 1"),
    member("Eka", "coordinator", null),
  ];
  const changes = answerFor(MARS, members);
  const { host } = showScreen(
    <Toasts>
      <RoomScreen id="exm_1" name="Bandung 1" me={ADMINISTRATOR} />
    </Toasts>,
  );
  await expect
    .poll(() => host.textContent)
    .toContain(WORDS.watchEverywhere("Eka"));
  expect(page.getByRole("checkbox", { name: "Ani" }).element()).toHaveProperty(
    "checked",
    true,
  );

  const since = { examination: "exm_3", room: null };
  members[0] = { ...joko, assignments: [...joko.assignments, since] };
  await userEvent.click(page.getByRole("checkbox", { name: "Joko" }));
  await userEvent.click(page.getByRole("checkbox", { name: "Ani" }));
  await userEvent.click(page.getByRole("button", { name: ENGLISH.save }));

  await expect.poll(() => changes).toHaveLength(2);
  expect(changes).toEqual([
    ["/v1/staff-members/stf_Ani", { assignments: [] }],
    [
      "/v1/staff-members/stf_Joko",
      {
        assignments: [
          ...joko.assignments,
          since,
          { examination: "exm_1", room: "Bandung 1" },
        ],
      },
    ],
  ]);
  await drawn();
  expect(host.textContent).not.toContain("printed before");
});

/** platform/staff-interface/examinations#Invigilator of a room renamed meanwhile */
test("nobody is assigned to a room that a colleague has given another name since", async () => {
  const sent: string[] = [];
  let held = MARS;
  const joko = member("Joko", "invigilator", null);
  answerRequests((path, body) => {
    if (body !== undefined) {
      sent.push(path);
    }
    return path.includes("/examinations/")
      ? held
      : path.endsWith(joko.id)
        ? joko
        : { data: [{ ...joko, assignments: [] }] };
  });
  const { host } = showScreen(
    <Toasts>
      <RoomScreen id="exm_1" name="Bandung 1" me={ADMINISTRATOR} />
    </Toasts>,
  );
  await userEvent.click(page.getByRole("checkbox", { name: "Joko" }));
  held = {
    ...MARS,
    rooms: MARS.rooms.map((room) =>
      room.name === "Bandung 1" ? { ...room, name: "Hall A" } : room,
    ),
  };

  await userEvent.click(page.getByRole("button", { name: ENGLISH.save }));

  await expect.poll(() => host.textContent).toContain(WORDS.isGone);
  expect(host.textContent).not.toContain(ENGLISH.saved);
  expect(sent).toEqual([]);
});

/** platform/staff-interface/examinations#Assignment refused */
test("hours are not changed while an assignment is refused, and both are sent once they are saved again", async () => {
  const changes = answerFor(
    MARS,
    [{ ...member("Joko", "invigilator", null), assignments: [] }],
    true,
  );
  const { host } = showScreen(
    <Toasts>
      <RoomScreen id="exm_1" name="Bandung 1" me={ADMINISTRATOR} />
    </Toasts>,
  );
  await expect.poll(() => host.querySelector("form")).not.toBeNull();
  await enterTime(WORDS.opens, "14", "00");
  await enterTime(WORDS.closes, "14", "30");
  await userEvent.click(page.getByRole("checkbox", { name: "Joko" }));
  const save = page.getByRole("button", { name: ENGLISH.save });
  await userEvent.click(save);
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBeTruthy();
  expect(changes.map(([path]) => path)).toEqual(["/v1/staff-members/stf_Joko"]);

  await userEvent.click(save);

  await expect.poll(() => host.textContent).toContain(ENGLISH.saved);
  expect(changes.map(([path]) => path)).toEqual([
    "/v1/staff-members/stf_Joko",
    "/v1/staff-members/stf_Joko",
    "/v1/examinations/exm_1",
  ]);
});

test.for([
  { isStored: false, sent: 2 },
  { isStored: true, sent: 1 },
])(
  "hours taken from a room are sent $sent times where the first answer was lost, and they were stored: $isStored",
  async ({ isStored, sent }) => {
    let held = MARS;
    let changes = 0;
    answerRequests((path, body) => {
      if (body === undefined) {
        return path.includes("/examinations/") ? held : { data: [] };
      }
      changes += 1;
      if (isStored || changes > 1) {
        const { rooms = [] } = JSON.parse(body) as UpdateExamination;
        held = withRooms(held, rooms);
      }
      return changes === 1
        ? Promise.reject(new TypeError("Failed to fetch"))
        : held;
    });
    const { host } = showScreen(
      <Toasts>
        <RoomScreen id="exm_1" name="Bandung 2" me={ADMINISTRATOR} />
      </Toasts>,
    );
    await expect.poll(() => host.querySelector("form")).not.toBeNull();
    for (const label of [WORDS.opens, WORDS.closes]) {
      const parts = page.getByRole("group", { name: label });
      for (const part of parts.getByRole("textbox").elements()) {
        await userEvent.fill(part, "");
      }
    }
    const save = page.getByRole("button", { name: ENGLISH.save });
    await userEvent.click(save);
    await expect.poll(() => host.querySelector("[role=alert]")).not.toBeNull();
    await userEvent.click(save);

    await expect.poll(() => host.textContent).toContain(ENGLISH.saved);
    expect(changes).toBe(sent);
    expect(held.rooms[0]).toEqual(roomWith("Bandung 2", 158));
  },
);

/** platform/staff-interface/examinations#Room with one time alone */
test("a room with one of its times alone is refused beside the other, and nothing is sent", async () => {
  const changes = answerFor({ ...MARS, rooms: [roomWith("Lab 9", 0)] }, []);
  const { host } = showScreen(
    <RoomScreen id="exm_1" name="Lab 9" me={ADMINISTRATOR} />,
  );
  await expect.poll(() => host.querySelector("form")).not.toBeNull();
  await enterTime(WORDS.opens, "09", "00");
  await userEvent.click(page.getByRole("button", { name: ENGLISH.save }));

  const closes = page.getByRole("group", { name: WORDS.closes });
  await expect
    .poll(() => closes.element().textContent)
    .toContain("within the examination's own");
  expect(changes).toEqual([]);
});

/** platform/staff-interface/examinations#Room renamed on its page */
test("a room typed wrongly is given its name on its page, which is then that of the new name", async () => {
  const lab = roomWith("Lab Komuter 1", 20);
  const changes = answerFor({ ...MARS, rooms: [...MARS.rooms, lab] }, []);
  const pageOf = (name: string) => (
    <RoomScreen key={name} id="exm_1" name={name} me={ADMINISTRATOR} />
  );
  const { host, show } = showScreen(pageOf(lab.name));
  await expect.element(page.getByLabelText(WORDS.name)).toHaveValue(lab.name);
  await userEvent.fill(page.getByLabelText(WORDS.name), " Lab Komputer 1");
  await userEvent.click(page.getByRole("button", { name: ENGLISH.save }));

  await expect
    .poll(() => window.location.pathname)
    .toBe("/examinations/exm_1/rooms/Lab%20Komputer%201");
  expect(changes).toEqual([
    [
      "/v1/examinations/exm_1",
      {
        rooms: [
          { name: "Bandung 2", opens_at: at(13), closes_at: at(13, 30) },
          { name: "Bandung 1", opens_at: at(8), closes_at: at(8, 30) },
          {
            name: "Lab Komputer 1",
            opens_at: null,
            closes_at: null,
            renamed_from: "Lab Komuter 1",
          },
        ],
      },
    ],
  ]);
  show(pageOf("Lab Komputer 1"));
  await expect
    .poll(() => host.textContent)
    .toContain(WORDS.printedBefore("Lab Komuter 1"));
  expect(host.textContent).toContain(WORDS.candidates(20));
});

/**
 * Answers for {@link MARS} and for Dewi, who is assigned to no room of it,
 * and refuses a change made on what is there no more. A colleague moves the
 * room "Bandung 1" to the hours given to `move`, and assigns Dewi to it.
 */
function answerForTwo() {
  const dewi: StaffMember = {
    ...member("Dewi", "invigilator", null),
    assignments: [],
  };
  const held = { examination: MARS, members: [dewi], version: 1, read: 0 };
  const changes: Changes = [];
  answerRequests((path, body, headers) => {
    if (!path.includes("/examinations/")) {
      return path.endsWith(dewi.id) ? held.members[0] : { data: held.members };
    }
    const tag = `"${String(held.version)}"`;
    if (body !== undefined) {
      if (headers.get("if-match") !== tag) {
        return Response.json(...refusal(412, "precondition_failed"));
      }
      const { rooms = [] } = JSON.parse(body) as UpdateExamination;
      changes.push([path, rooms.find(({ name }) => name !== "Bandung 2")]);
      held.examination = withRooms(held.examination, rooms);
      held.version += 1;
    }
    held.read = body === undefined ? held.version : held.read;
    return Response.json(held.examination, {
      headers: { etag: `"${String(held.version)}"` },
    });
  });
  const move = (opens: string, closes: string) => {
    held.examination = withRooms(
      held.examination,
      held.examination.rooms.map((room) =>
        room.name === "Bandung 2"
          ? room
          : { ...room, opens_at: opens, closes_at: closes },
      ),
    );
    held.version += 1;
    held.members = [
      { ...dewi, assignments: [{ examination: "exm_1", room: "Bandung 1" }] },
    ];
  };
  /** Whether the screen has asked for the examination as it is now. */
  const isRead = () => held.read === held.version;
  return { changes, move, isRead };
}

/** What the field `label` shows as its hour and its minute. */
function timeIn(label: string): readonly string[] {
  const field = page.getByRole("group", { name: label });
  return [ENGLISH.time.parts.hour, ENGLISH.time.parts.minute].map(
    (part) => (field.getByLabelText(part).element() as HTMLInputElement).value,
  );
}

/** What the field `label` says of a change made meanwhile, if it does. */
function saidAt(label: string): string | undefined {
  const said = /This was changed.*in its place\./;
  const field = page.getByRole("group", { name: label }).element();
  return said.exec(field.textContent)?.[0];
}

/** platform/staff-interface/examinations#Room renamed after a colleague moved it */
test("a new name entered before a colleague moved the room and gave it an invigilator changes neither", async () => {
  const { changes, move } = answerForTwo();
  const screen = (
    <Toasts>
      <RoomScreen id="exm_1" name="Bandung 1" me={ADMINISTRATOR} />
    </Toasts>
  );
  const { host, show } = showScreen(screen);
  await userEvent.fill(page.getByLabelText(WORDS.name), "Bandung 1, Hall A");
  show(<p>The rooms</p>);
  move(at(14), at(14, 30));

  show(screen);

  await expect
    .element(page.getByLabelText(WORDS.name))
    .toHaveValue("Bandung 1, Hall A");
  expect(host.textContent).toContain(ENGLISH.restored);
  expect(timeIn(WORDS.opens)).toEqual(["14", "00"]);
  expect(timeIn(WORDS.closes)).toEqual(["14", "30"]);
  expect(page.getByRole("checkbox", { name: "Dewi" }).element()).toHaveProperty(
    "checked",
    true,
  );
  await userEvent.click(page.getByRole("button", { name: ENGLISH.save }));
  await expect.poll(() => host.textContent).toContain(ENGLISH.saved);
  expect(changes).toEqual([
    [
      "/v1/examinations/exm_1",
      {
        name: "Bandung 1, Hall A",
        opens_at: at(14),
        closes_at: at(14, 30),
        renamed_from: "Bandung 1",
      },
    ],
  ]);
});

/** platform/staff-interface/examinations#Entered on the page of a room and not saved */
test("a time entered for a room and not saved is there again and said to be, until it is thrown away or saved", async () => {
  const { changes } = answerForTwo();
  const screen = (
    <Toasts>
      <RoomScreen id="exm_1" name="Bandung 1" me={ADMINISTRATOR} />
    </Toasts>
  );
  const { host, show } = showScreen(screen);
  const enterAndReturn = async () => {
    await expect.element(page.getByLabelText(WORDS.name)).toBeVisible();
    await enterTime(WORDS.closes, "09", "00");
    expect(host.textContent).not.toContain(ENGLISH.restored);
    show(<p>The rooms</p>);
    show(screen);
    await expect.poll(() => host.textContent).toContain(ENGLISH.restored);
    expect(timeIn(WORDS.closes)).toEqual(["09", "00"]);
  };
  await enterAndReturn();
  await userEvent.click(page.getByRole("button", { name: ENGLISH.startOver }));
  await expect.poll(() => timeIn(WORDS.closes)).toEqual(["08", "30"]);

  await enterAndReturn();
  await userEvent.click(page.getByRole("button", { name: ENGLISH.save }));
  await expect.poll(() => host.textContent).toContain(ENGLISH.saved);
  expect(host.textContent).not.toContain(ENGLISH.restored);
  expect(timeIn(WORDS.closes)).toEqual(["09", "00"]);
  expect(changes).toHaveLength(1);
});

/** platform/staff-interface/examinations#Hours of a room changed by two people */
test("a room whose hours a colleague changed too keeps the time entered, says so there, and shows the rest as it is", async () => {
  const { changes, move, isRead } = answerForTwo();
  const { host } = showScreen(
    <Toasts>
      <RoomScreen id="exm_1" name="Bandung 1" me={ADMINISTRATOR} />
    </Toasts>,
  );
  await expect.element(page.getByLabelText(WORDS.name)).toBeVisible();
  await enterTime(WORDS.opens, "08", "15");
  move(at(8, 10), at(9));
  const save = page.getByRole("button", { name: ENGLISH.save });
  await userEvent.click(save);

  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toContain(ENGLISH.problems.precondition_failed);
  expect(timeIn(WORDS.opens)).toEqual(["08", "15"]);
  expect(saidAt(WORDS.opens)).toBe(
    ENGLISH.changedMeanwhile("16 Jan 2027, 08:10"),
  );
  expect(timeIn(WORDS.closes)).toEqual(["09", "00"]);
  expect(saidAt(WORDS.closes)).toBeUndefined();
  const dewi = page.getByRole("checkbox", { name: "Dewi" });
  await expect.element(dewi).toBeChecked();
  expect(changes).toEqual([]);

  await userEvent.click(save);
  await expect.poll(() => host.textContent).toContain(ENGLISH.saved);
  const moved = { name: "Bandung 1", opens_at: at(8, 15), closes_at: at(9) };
  expect(changes).toEqual([["/v1/examinations/exm_1", moved]]);

  // What is saved is no entry any more, which a later change would meet.
  await expect.poll(isRead).toBe(true);
  await drawn();
  move(at(10), at(10, 30));
  await userEvent.fill(page.getByLabelText(WORDS.name), "Bandung 1, Hall A");
  await userEvent.click(save);
  await expect.poll(() => timeIn(WORDS.opens)).toEqual(["10", "00"]);
  expect(timeIn(WORDS.closes)).toEqual(["10", "30"]);
  expect(saidAt(WORDS.opens)).toBeUndefined();
});

/** platform/staff-interface/examinations#Room renamed as another */
test("a room given the name of another is refused beside its name, and nothing is sent", async () => {
  const changes = answerFor(MARS, []);
  showScreen(<RoomScreen id="exm_1" name="Bandung 2" me={ADMINISTRATOR} />);
  await userEvent.fill(page.getByLabelText(WORDS.name), "Ban\u{AD}dung 1 ");
  await userEvent.click(page.getByRole("button", { name: ENGLISH.save }));

  await expect
    .element(page.getByLabelText(WORDS.name))
    .toHaveAccessibleDescription(WORDS.nameRule);
  expect(changes).toEqual([]);
});

/** platform/staff-interface/examinations#Rooms made before anybody is in one */
test("rooms are added one after another by their names alone, and the candidates are then to be divided", async () => {
  const changes = answerFor(
    {
      ...MARS,
      entries: 60,
      rooms: [],
      without_room: { entries: 60, without_attempt: 60 },
    },
    [],
  );
  const { host } = showScreen(<RoomsScreen id="exm_1" me={ADMINISTRATOR} />);
  await expect.poll(() => host.textContent).toContain(WORDS.none);
  expect(page.getByRole("link", { name: WORDS.divide(60) }).query()).toBeNull();

  const name = page.getByLabelText(WORDS.name);
  for (const [before, room] of ["Lab 1", "Lab 2", "Lab 3"].entries()) {
    await userEvent.fill(name, room);
    await userEvent.keyboard("{Enter}");
    await expect.poll(() => rows(host)).toHaveLength(before + 1);
    await expect.element(name).toHaveFocus();
    await expect.element(name).toHaveValue("");
  }

  expect(rows(host).map((row) => row?.slice(0, 17))).toEqual([
    "Lab 10 candidates",
    "Lab 20 candidates",
    "Lab 30 candidates",
  ]);
  expect(changes.at(-1)).toEqual([
    "/v1/examinations/exm_1",
    {
      rooms: ["Lab 1", "Lab 2", "Lab 3"].map((each) => ({
        name: each,
        opens_at: null,
        closes_at: null,
      })),
    },
  ]);
  await expect
    .element(page.getByRole("link", { name: WORDS.divide(60) }))
    .toHaveAttribute("href", "/examinations/exm_1/room-division");
});

/** platform/staff-interface/examinations#Room whose name is taken */
test("a room added by the name of another is refused beside its name, and nothing is sent", async () => {
  const changes = answerFor(MARS, [member("Ani", "invigilator", "Bandung 1")]);
  showScreen(<RoomsScreen id="exm_1" me={ADMINISTRATOR} />);
  for (const typed of ["Bandung 1 ", " ", "Bandung\u{A0}\u{200B}1"]) {
    await userEvent.fill(page.getByLabelText(WORDS.name), typed);
    await userEvent.click(page.getByRole("button", { name: WORDS.add }));
    await expect
      .element(page.getByLabelText(WORDS.name))
      .toHaveAccessibleDescription(WORDS.nameRule);
    await expect.element(page.getByLabelText(WORDS.name)).toHaveValue(typed);
  }
  expect(changes).toEqual([]);
});

test("a room that the platform refuses to add stays in its field", async () => {
  answerRequests((path, body) =>
    body !== undefined
      ? Response.json(
          ...refusal(422, "invalid_request", [
            { field: "/rooms/2/name", detail: "refused" },
          ]),
        )
      : path.includes("/examinations/")
        ? MARS
        : { data: [] },
  );
  showScreen(<RoomsScreen id="exm_1" me={ADMINISTRATOR} />);
  await userEvent.fill(page.getByLabelText(WORDS.name), "=Lab 9");
  await userEvent.click(page.getByRole("button", { name: WORDS.add }));

  await expect
    .element(page.getByLabelText(WORDS.name))
    .toHaveAccessibleDescription(WORDS.nameRule);
  await expect.element(page.getByLabelText(WORDS.name)).toHaveValue("=Lab 9");
});

test("a room typed while another is added waits in its field", async () => {
  const adding = heldAnswer();
  const changes: string[] = [];
  answerRequests((path, body) => {
    if (body !== undefined) {
      changes.push(body);
      return adding.answer;
    }
    return path.includes("/examinations/") ? MARS : { data: [] };
  });
  const { host } = showScreen(<RoomsScreen id="exm_1" me={ADMINISTRATOR} />);
  const name = page.getByLabelText(WORDS.name);
  for (const room of ["Lab 4", "Lab 5"]) {
    await userEvent.fill(name, room);
    await userEvent.keyboard("{Enter}");
  }
  await adding.give({ ...MARS, rooms: [...MARS.rooms, roomWith("Lab 4", 0)] });

  await expect.poll(() => rows(host)).toHaveLength(3);
  await expect.element(name).toHaveValue("Lab 5");
  expect(changes).toHaveLength(1);
});

/** platform/staff-interface/examinations#Room that nobody needs */
test("a room that nobody is in leaves the list at the first press, and is back with its hours at the second", async () => {
  const lab = roomWith("Lab 4", 0, {
    opens_at: at(13),
    closes_at: at(13, 30),
  });
  const changes = answerFor({ ...MARS, rooms: [...MARS.rooms, lab] }, []);
  const { host } = showScreen(
    <Toasts>
      <RoomsScreen id="exm_1" me={ADMINISTRATOR} />
    </Toasts>,
  );
  await expect.poll(() => rows(host)).toHaveLength(3);
  const before = rows(host);
  expect(
    page.getByRole("button", { name: /^Remove / }).elements(),
  ).toHaveLength(1);

  await userEvent.click(
    page.getByRole("button", { name: WORDS.removeRoom("Lab 4") }),
  );
  await expect.poll(() => rows(host)).toHaveLength(2);
  await userEvent.click(page.getByRole("button", { name: ENGLISH.undo }));

  await expect.poll(() => rows(host)).toEqual(before);
  expect(changes.map(([, change]) => change)).toEqual([
    {
      rooms: [
        { name: "Bandung 2", opens_at: at(13), closes_at: at(13, 30) },
        { name: "Bandung 1", opens_at: at(8), closes_at: at(8, 30) },
      ],
    },
    {
      rooms: [
        { name: "Bandung 2", opens_at: at(13), closes_at: at(13, 30) },
        { name: "Bandung 1", opens_at: at(8), closes_at: at(8, 30) },
        { name: "Lab 4", opens_at: at(13), closes_at: at(13, 30) },
      ],
    },
  ]);
});

/** platform/staff-interface/examinations#Session cancelled once the other is over */
test("no candidates are offered a room that is over", async () => {
  runAt(10);
  answerFor(MARS, []);
  const { host } = showScreen(
    <RoomScreen id="exm_1" name="Bandung 2" me={ADMINISTRATOR} />,
  );
  await expect.poll(() => host.querySelector("form")).not.toBeNull();
  expect(host.textContent).not.toContain(WORDS.unused);
});

test("the page of a room that the examination has no more says so", async () => {
  answerFor(MARS, []);
  const { host } = showScreen(
    <RoomScreen id="exm_1" name="Bandung 3" me={ADMINISTRATOR} />,
  );
  await expect.poll(() => host.textContent).toContain(WORDS.isGone);
  expect(host.querySelector("form")).toBeNull();
});

/** An examination of the rooms "Lab 1, Jumat" to "Lab 6, Sabtu", of 3 each. */
const SESSIONS: ExaminationInFull = {
  ...MARS,
  entries: 36,
  rooms: ["Jumat", "Sabtu"].flatMap((day) =>
    [1, 2, 3, 4, 5, 6].map((lab) => roomWith(`Lab ${String(lab)}, ${day}`, 3)),
  ),
  without_room: { entries: 0, without_attempt: 0 },
};

/** The names of the rooms offered, those ticked marked so. */
function offered(host: HTMLElement): readonly string[] {
  return [...host.querySelectorAll<HTMLInputElement>("[type=checkbox]")].map(
    (box) =>
      `${box.labels?.[0]?.textContent ?? ""}${box.checked ? " (ticked)" : ""}`,
  );
}

/** platform/staff-interface/examinations#Rooms of one session of many */
test("the rooms found by their name are given their times by one change, and the list tells which have none of their own", async () => {
  const changes = answerFor(SESSIONS, []);
  const { host, show } = showScreen(<TimesOfRooms id="exm_1" />);
  await expect.poll(() => offered(host)).toHaveLength(12);
  await userEvent.fill(page.getByLabelText(WORDS.find), "sabtu");
  await expect.poll(() => offered(host)).toHaveLength(6);
  await userEvent.click(page.getByRole("button", { name: WORDS.chooseAll(6) }));
  await enterTime(WORDS.opens, "14", "00");
  await enterTime(WORDS.closes, "14", "30");
  await userEvent.click(page.getByRole("button", { name: WORDS.setTimes(6) }));

  await expect.poll(() => changes).toHaveLength(1);
  expect(changes).toEqual([
    [
      "/v1/examinations/exm_1",
      {
        rooms: SESSIONS.rooms.map(({ name }) => ({
          name,
          opens_at: name.endsWith("Sabtu") ? at(14) : null,
          closes_at: name.endsWith("Sabtu") ? at(14, 30) : null,
        })),
      },
    ],
  ]);
  await expect
    .poll(() => window.location.pathname + window.location.search)
    .toBe(
      `/examinations/exm_1/rooms?${new URLSearchParams({ printed: WORDS.formerTimes }).toString()}`,
    );
  show(<RoomsScreen id="exm_1" me={ADMINISTRATOR} />);
  await expect.poll(() => rows(host)).toHaveLength(12);
  expect(rows(host).filter((row) => row?.includes(WORDS.untimed))).toEqual(
    [1, 2, 3, 4, 5, 6].map(
      (lab) => expect.stringContaining(`Lab ${String(lab)}, Jumat`) as unknown,
    ),
  );
});

test("times refused for each room ticked are told once, at their field", async () => {
  const errors = SESSIONS.rooms.map((_, place) => ({
    field: `/rooms/${String(place)}/closes_at`,
    detail: "must be after opens_at",
  }));
  answerRequests((_, body) =>
    body === undefined
      ? SESSIONS
      : Response.json(...refusal(422, "invalid_request", errors)),
  );
  const { host } = showScreen(<TimesOfRooms id="exm_1" />);
  await userEvent.click(
    page.getByRole("button", { name: WORDS.chooseAll(12) }),
  );
  await enterTime(WORDS.opens, "14", "00");
  await enterTime(WORDS.closes, "13", "00");
  await userEvent.click(page.getByRole("button", { name: WORDS.setTimes(12) }));
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(ENGLISH.problems.invalid_request);
  expect(
    page.getByRole("group", { name: WORDS.closes }).element().textContent,
  ).toContain("within the examination's own");
});

/** platform/staff-interface/examinations#Room ticked before others are found */
test("a room ticked stays in view, and is counted, while others are found", async () => {
  answerFor(SESSIONS, []);
  const { host } = showScreen(<TimesOfRooms id="exm_1" />);
  await userEvent.click(page.getByLabelText("Lab 4, Jumat"));
  await userEvent.fill(page.getByLabelText(WORDS.find), "lab 2");
  await expect
    .poll(() => offered(host))
    .toEqual(["Lab 2, Jumat", "Lab 2, Sabtu", "Lab 4, Jumat (ticked)"]);
  await userEvent.click(page.getByRole("button", { name: WORDS.chooseAll(2) }));
  await expect
    .poll(() => page.getByRole("button", { name: WORDS.setTimes(3) }).query())
    .not.toBeNull();
});

/** platform/staff-interface/examinations#One time for several rooms */
test("several rooms with one of their times alone are refused beside the other, and nothing is sent", async () => {
  const changes = answerFor(SESSIONS, []);
  showScreen(<TimesOfRooms id="exm_1" />);
  await userEvent.click(page.getByLabelText("Lab 4, Jumat"));
  await userEvent.click(page.getByLabelText("Lab 5, Jumat"));
  await enterTime(WORDS.opens, "14", "00");
  await userEvent.click(page.getByRole("button", { name: WORDS.setTimes(2) }));
  const refused = (name: string) =>
    page.getByRole("group", { name }).element().textContent;
  await expect
    .poll(() => refused(WORDS.closes))
    .toContain("within the examination's own");
  expect(refused(WORDS.opens)).not.toContain("within");
  expect(changes).toEqual([]);
});
