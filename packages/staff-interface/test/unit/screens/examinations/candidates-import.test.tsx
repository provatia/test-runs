/** The list of an examination's candidates as a file. */
import type {
  Entry,
  ExaminationInFull,
  Me,
  TakenList,
} from "@provatia/platform-client";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { MeContext } from "../../../../src/api/staff-session.ts";
import { ENGLISH as CANDIDATES } from "../../../../src/locales/candidates/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ENGLISH as LISTS } from "../../../../src/locales/list-entry/english.ts";
import { ExaminationCandidates } from "../../../../src/screens/examinations/candidates.tsx";
import { writeWorkbook } from "../../../../src/spreadsheets/workbook.ts";
import { Toasts } from "../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  cellsOf,
  giveList,
  press,
  savedFiles,
  settle,
  shownButton,
  showScreen,
} from "../../../support.tsx";
import {
  COORDINATOR,
  DRAFT,
  INVIGILATOR_OF_LAB_2,
  refusal,
  roomWith,
} from "./support.ts";

const WORDS = EXAMINATIONS.examinations;

const HEADINGS = [
  LISTS.headings.reference,
  LISTS.headings.name,
  LISTS.headings.room,
  "Nilai SKD",
  LISTS.headings.context_values,
];

const NOTHING: TakenList = {
  entered: 0,
  registered: 0,
  unchanged: 0,
  withdrawn: 0,
  released: 0,
  changes: [],
};

/** The entry of `name`, with `reference`, and what else it holds. */
function entryOf(
  reference: string,
  name: string,
  held: Partial<Entry> = {},
): Entry {
  return {
    id: reference,
    candidate_record: reference,
    name,
    reference,
    state: "absent",
    attempt_count: 0,
    attempt_open: false,
    room: null,
    created_at: "2027-01-11T08:00:00Z",
    ...held,
  };
}

const ANI = entryOf("P001", "Ani", {
  room: "Sabtu pagi",
  context_values: { CHOSEN: { list: { identifier: ["PSI"] } } },
  outcomes: { SKD: 398 },
});
const BUDI = entryOf("P002", "Budi", { outcomes: { SKD: 377 } });
const CITRA = entryOf("P003", "Citra");
const DIAN = entryOf("P004", "Dian", { state: "withdrawn" });

/** A list as the screen sends it. */
interface SentList {
  readonly candidates: readonly { readonly reference: string }[];
  readonly preview?: boolean;
  readonly reason?: string;
}

/** The score and the part that {@link showCandidates} needs of each. */
const NEEDS: ExaminationInFull["candidate_needs"] = {
  scores: [
    {
      identifier: "SKD",
      label: "Nilai SKD",
      number_type: "float",
      minimum: 0,
      maximum: 550,
    },
  ],
  parts: [{ identifier: "PSI", title: "Psikotes", variable: "CHOSEN" }],
};

const ADMINISTRATOR: Me = {
  ...COORDINATOR,
  roles: ["administrator"],
  scopes: ["entries:write", "candidates:write", "results:write"],
};

/**
 * The candidates `entries` of a draft that needs `needs` of each and has
 * `rooms`, as `me` sees them, whose lists `answer` answers.
 */
function showCandidates(
  entries: readonly Entry[],
  answer: (list: SentList, headers: Headers) => unknown = () => NOTHING,
  rooms: ExaminationInFull["rooms"] = [],
  needs = NEEDS,
  me = ADMINISTRATOR,
) {
  const sent: SentList[] = [];
  answerRequests((path, body, headers) => {
    if (path.endsWith("/entries/import")) {
      const list = JSON.parse(body ?? "") as SentList;
      sent.push(list);
      return answer(list, headers);
    }
    return path.includes("/entries")
      ? { data: entries }
      : {
          ...DRAFT,
          rooms,
          entries: entries.length,
          candidate_needs: needs,
        };
  });
  const { host } = showScreen(
    <MeContext value={me}>
      <Toasts>
        <ExaminationCandidates id="exm_1" me={me} />
      </Toasts>
    </MeContext>,
  );
  return { host, sent };
}

/** The texts of the cells of the table that `host` shows, by row. */
function faultsOf(host: HTMLElement): readonly (readonly string[])[] {
  return [...host.querySelectorAll("tbody tr")].map((row) =>
    [...row.children].map((cell) => cell.textContent),
  );
}

/** platform/staff-interface/examinations#List saved, corrected, and entered */
test("the list saved is entered again with two scores changed, each shown from what to what first", async () => {
  const saved = savedFiles();
  const { host, sent } = showCandidates([ANI, BUDI, CITRA], ({ preview }) => ({
    ...NOTHING,
    unchanged: 1,
    changes: [
      {
        reference: "P002",
        room: null,
        context_values: {},
        outcomes: { SKD: 377 },
      },
      { reference: "P003", room: null, context_values: {}, outcomes: {} },
    ],
    ...(preview === true ? {} : { entered: 0 }),
  }));
  await expect.poll(() => host.querySelectorAll("li").length).toBe(3);
  press(await shownButton(host, WORDS.list.download));
  await expect.poll(() => saved).toHaveLength(1);
  expect(saved[0]?.name).toBe(`${WORDS.list.fileName} ${DRAFT.title}.xlsx`);
  expect(await cellsOf(saved[0])).toEqual([
    HEADINGS,
    ["P001", "Ani", "Sabtu pagi", "398", "Psikotes"],
    ["P002", "Budi", "", "377"],
    ["P003", "Citra"],
  ]);

  const corrected = await writeWorkbook(HEADINGS, [
    ["P001", "Ani", "Sabtu pagi", 398, "psikotes "],
    ["P002", "Budi", "", "387"],
    ["P003", "Citra", "", 366],
  ]);
  giveList(host, corrected, "SKB.xlsx");
  const change = await shownButton(host, WORDS.list.changeScores(2));
  expect(host.querySelector("h1")?.textContent).toBe(
    WORDS.list.wouldChangeScores(2, "Nilai SKD"),
  );
  expect(host.textContent).toContain(WORDS.list.same(1));
  expect(
    [...host.querySelectorAll("li")].map((row) => row.textContent),
  ).toEqual([
    `BudiP002Nilai SKD: ${CANDIDATES.becomes("377", "387")}`,
    `CitraP003Nilai SKD: ${CANDIDATES.becomes(WORDS.list.nothing, "366")}`,
  ]);
  const candidates = [
    {
      reference: "P001",
      name: "Ani",
      room: "Sabtu pagi",
      context_values: { CHOSEN: { list: { identifier: ["PSI"] } } },
      outcomes: { SKD: 398 },
    },
    { reference: "P002", name: "Budi", outcomes: { SKD: 387 } },
    { reference: "P003", name: "Citra", outcomes: { SKD: 366 } },
  ];
  expect(sent).toEqual([{ preview: true, candidates }]);

  await userEvent.click(change);
  await expect.poll(() => host.textContent).toContain(WORDS.list.entered(0, 2));
  expect(sent.at(-1)).toEqual({ candidates });
  expect(host.querySelector("h1")?.textContent).toBe(WORDS.entries);
});

/** platform/staff-interface/examinations#Candidate without an interview in the list */
test("a score that a candidate has not is entered and saved as a hyphen", async () => {
  const saved = savedFiles();
  const without = entryOf("P005", "Eka", { outcomes: { SKD: null } });
  const { host, sent } = showCandidates([CITRA, without], () => ({
    ...NOTHING,
    unchanged: 1,
    changes: [
      { reference: "P003", room: null, context_values: {}, outcomes: {} },
    ],
  }));
  press(await shownButton(host, WORDS.list.download));
  await expect.poll(() => saved).toHaveLength(1);
  expect((await cellsOf(saved[0])).map((cells) => cells[3])).toEqual([
    "Nilai SKD",
    undefined,
    "-",
  ]);
  giveList(
    host,
    "Number;Name;Nilai SKD\nP003;Citra;-\nP005;Eka;-\n",
    "SKB.csv",
  );
  await expect
    .poll(() => sent.at(-1)?.candidates)
    .toEqual([
      { reference: "P003", name: "Citra", outcomes: { SKD: null } },
      { reference: "P005", name: "Eka", outcomes: { SKD: null } },
    ]);
  await expect
    .poll(() => host.textContent)
    .toContain(
      CANDIDATES.becomes(WORDS.list.nothing, WORDS.noScoreOf("Nilai SKD")),
    );
});

/** platform/staff-interface/examinations#First list of an examination */
test("the page of an examination whose first list is entered offers the list of who is in, and no empty one", async () => {
  const entries: Entry[] = [];
  const { host } = showCandidates(entries, ({ preview }) => {
    if (preview !== true) {
      entries.push(ANI, BUDI);
    }
    return { ...NOTHING, entered: 2 };
  });
  await shownButton(host, LISTS.downloadEmpty);
  giveList(host, "Number,Name\nP001,Ani\nP002,Budi\n", "SKB.csv");
  await userEvent.click(await shownButton(host, WORDS.list.enter(2)));
  await shownButton(host, WORDS.list.download);
  expect(() => buttonOf(host, LISTS.downloadEmpty)).toThrow();
});

/** platform/staff-interface/examinations#Scores and parts of one name in a list */
test("the list saved is entered again as it was where a test calls two scores and two parts alike", async () => {
  const saved = savedFiles();
  const held = entryOf("P001", "Ani", {
    context_values: { CHOSEN: { list: { identifier: ["PHYS2", "CHEM"] } } },
    outcomes: { FIRST: 60, SECOND: 70 },
  });
  const { host, sent } = showCandidates([held], () => NOTHING, [], {
    scores: ["FIRST", "SECOND"].map((identifier) => ({
      identifier,
      label: "Nilai SKD",
      number_type: "float",
    })),
    parts: [
      { identifier: "PHYS1", title: "Fisika", variable: "CHOSEN" },
      { identifier: "PHYS2", title: "Fisika", variable: "CHOSEN" },
      { identifier: "CHEM", title: "Kimia; praktik", variable: "CHOSEN" },
    ],
  });
  press(await shownButton(host, WORDS.list.download));
  await expect.poll(() => saved).toHaveLength(1);
  giveList(host, saved[0] ?? "", "SKB.xlsx");
  await expect
    .poll(() => sent)
    .toEqual([
      {
        preview: true,
        candidates: [
          {
            reference: held.reference,
            name: held.name,
            context_values: held.context_values,
            outcomes: held.outcomes,
          },
        ],
      },
    ]);
});

/** platform/staff-interface/examinations#List of candidates with faults */
test("each fault of a list stands with its line and what may stand there, whoever finds it", async () => {
  const { host } = showCandidates([ANI], () =>
    Response.json(
      ...refusal(422, "invalid_request", [
        { field: "/candidates/1/name", detail: "is not the name" },
      ]),
    ),
  );
  await shownButton(host, WORDS.list.download);
  // Headings in the other language, as a colleague saved them.
  giveList(
    host,
    "Nomor;Nama;Nilai SKD;Bagian pilihan\nP001;Ani;4000;\nP002;Bud;387;Psikotest\nP001;;400;\n#N/A;#NAME?;;\n",
    "SKB.csv",
  );
  await expect
    .poll(() => faultsOf(host))
    .toEqual([
      ["2", "Nilai SKD", "4000", WORDS.list.scoreRule(false, "0", "550")],
      ["3", "Bagian pilihan", "Psikotest", expect.stringContaining("Psikotes")],
      ["3", "Nama", "Bud", WORDS.list.nameRule],
      ["4", "Nomor", "P001", LISTS.alsoAt(2)],
      ["5", "Nomor", "#N/A", LISTS.formulaError],
      ["5", "Nama", "#NAME?", LISTS.formulaError],
    ]);
  expect(host.querySelector("h1")?.textContent).toBe(LISTS.toCorrect(4));

  // A column that a new number needs, and that the list does not have.
  giveList(host, "Nomor\nP001\nP009\n", "SKB.csv");
  await expect
    .poll(() => faultsOf(host))
    .toEqual([["3", LISTS.headings.name, "", WORDS.list.nameRule]]);
});

/** platform/staff-interface/actions#Heading that the test does not know */
test("a list whose score stands under a heading that the test does not know says that it is not read", async () => {
  const { host } = showCandidates([ANI], () => ({ ...NOTHING, unchanged: 1 }));
  await shownButton(host, WORDS.list.download);
  giveList(host, "Number;Nilai SKDD\nP001;400\n", "SKB.csv");
  await expect
    .poll(() => host.querySelector("h1")?.textContent)
    .toBe(WORDS.list.wouldChangeNothing);
  expect(host.textContent).toContain(LISTS.notRead("“Nilai SKDD”"));
  expect(host.querySelector("[type=submit]")).toBeNull();
});

/** platform/staff-interface/examinations#List with a column of classes */
test.for([
  ["Kelas", WORDS.enterGroups],
  ["Alamat", undefined],
] as const)(
  "a list with the unread column %s leads to where groups are entered only if it is one of classes",
  async ([column, way]) => {
    const { host } = showCandidates([ANI], () => ({
      ...NOTHING,
      unchanged: 1,
    }));
    await shownButton(host, WORDS.list.download);
    giveList(host, `Nomor;${column}\nP001;X-1\n`, "X-1.csv");
    await expect
      .poll(() => host.textContent)
      .toContain(LISTS.notRead(`“${column}”`));
    expect(
      host.querySelector("a[href='/candidates/import']")?.textContent,
    ).toBe(way);
    expect(host.textContent.includes(WORDS.list.groupsUnread)).toBe(
      way !== undefined,
    );
  },
);

/** platform/staff-interface/examinations#Released scores in a list */
test("a list that changes released scores is sent with the one reason it asks for, and is held already where its first answer was lost", async () => {
  const { host, sent } = showCandidates([ANI, BUDI], ({ reason }) =>
    reason === undefined
      ? {
          ...NOTHING,
          released: 2,
          changes: [ANI, BUDI].map(({ reference, room, outcomes }) => ({
            reference,
            room,
            context_values: {},
            outcomes,
          })),
        }
      : { ...NOTHING, unchanged: 2 },
  );
  await shownButton(host, WORDS.list.download);
  giveList(host, "Number,Nilai SKD\nP001,400\nP002,387\n", "SKB.csv");
  await userEvent.click(await shownButton(host, WORDS.list.changeScores(2)));
  await expect.poll(() => host.textContent).toContain(WORDS.scoreReasonRule);
  expect(sent).toHaveLength(1);
  const [field] = host.querySelectorAll<HTMLInputElement>("[type=text]");
  expect(document.activeElement).toBe(field);
  await userEvent.fill(field ?? host, "Corrected list of the first stage");
  await userEvent.click(buttonOf(host, WORDS.list.changeScores(2)));
  await expect
    .poll(() => sent.at(-1)?.reason)
    .toBe("Corrected list of the first stage");
  expect(sent).toHaveLength(2);
  await expect.poll(() => host.textContent).toContain(WORDS.list.same(2));
});

/** platform/staff-interface/actions#Score corrected while a list is looked at */
test("a list is not taken once a colleague has corrected a score of it, and shows what it would change then", async () => {
  const held = { P001: 350, P002: 377 };
  const { host, sent } = showCandidates([ANI, BUDI], (list, headers) => {
    const tag = JSON.stringify(JSON.stringify(held));
    const changes = [
      ...(held.P001 === 350 ? [] : [{ reference: "P001", score: held.P001 }]),
      { reference: "P002", score: held.P002 },
    ].map(({ reference, score }) => ({
      reference,
      room: null,
      context_values: {},
      outcomes: { SKD: score },
    }));
    return list.preview === true || headers.get("if-match") === tag
      ? Response.json(
          { ...NOTHING, unchanged: 2 - changes.length, changes },
          { headers: { ETag: tag } },
        )
      : Response.json(...refusal(412, "precondition_failed"));
  });
  await shownButton(host, WORDS.list.download);
  giveList(host, "Number,Nilai SKD\nP001,350\nP002,387\n", "SKB.csv");
  const change = await shownButton(host, WORDS.list.changeScores(1));
  held.P001 = 450;
  await userEvent.click(change);

  const both = await shownButton(host, WORDS.list.changeScores(2));
  expect(host.textContent).toContain(
    `${WORDS.list.entered(0, 0)} ${WORDS.list.changedSince}`,
  );
  expect(host.textContent).toContain(CANDIDATES.becomes("450", "350"));
  expect(sent.map(({ preview }) => preview)).toEqual([true, undefined, true]);

  await userEvent.click(both);
  await expect.poll(() => host.textContent).toContain(WORDS.list.entered(0, 2));
});

/** platform/staff-interface/actions#Long list refused at its second part */
test.each(["another score", "a fault"])(
  "a list of 1,001 whose second part finds %s says that the first was entered, and what is left",
  async (found) => {
    /** What the platform holds of the candidates, by their references. */
    const held = new Map<string, number>();
    const { host, sent } = showCandidates([], (list, headers) => {
      const [first] = list.candidates;
      const last = held.get("P1001");
      const isLast = first?.reference === "P1001";
      const tag = `"${String(held.size)}-${String(last)}"`;
      const isLook = list.preview === true;
      if (isLast && last !== undefined && isLook && found === "a fault") {
        const field = "/candidates/0/outcomes/SKD";
        return Response.json(...refusal(422, "invalid_request", [{ field }]));
      }
      if (isLast && !isLook && headers.get("if-match") !== tag) {
        return Response.json(...refusal(412, "precondition_failed"));
      }
      const isHeld = held.has(first?.reference ?? "");
      if (!isLook) {
        for (const { reference } of list.candidates) {
          held.set(reference, 350);
        }
      }
      const count = list.candidates.length;
      const changes =
        isLast && last === 450
          ? [
              {
                reference: "P1001",
                room: null,
                context_values: {},
                outcomes: { SKD: last },
              },
            ]
          : [];
      return Response.json(
        {
          ...NOTHING,
          ...(isHeld
            ? { unchanged: count - changes.length }
            : { entered: count }),
          changes,
        },
        { headers: { ETag: tag } },
      );
    });
    await shownButton(host, LISTS.downloadEmpty);
    const lines = Array.from(
      { length: 1001 },
      (_, place) => `P${String(place + 1).padStart(4, "0")},Ani,350`,
    );
    giveList(host, `Number,Name,Nilai SKD\n${lines.join("\n")}\n`, "SKB.csv");
    const enter = await shownButton(host, WORDS.list.enter(1001));
    held.set("P1001", 450);
    await userEvent.click(enter);

    const done = WORDS.list.entered(1000, 0);
    if (found === "a fault") {
      await expect.poll(() => faultsOf(host)).toHaveLength(1);
      expect(host.textContent).toContain(LISTS.ofLines(1001, "SKB.csv", done));
      return;
    }
    const change = await shownButton(host, WORDS.list.changeScores(1));
    expect(host.textContent).toContain(`${done} ${WORDS.list.changedSince}`);
    expect(host.textContent).toContain(WORDS.list.same(1000));
    expect(host.textContent).toContain(CANDIDATES.becomes("450", "350"));
    await userEvent.click(change);
    await expect
      .poll(() => host.textContent)
      .toContain(WORDS.list.entered(0, 1));
    expect(sent.map(({ preview = false }) => preview)).toEqual(
      [true, false, true, false].flatMap((look) => [look, look]),
    );
  },
);

/** platform/staff-interface/examinations#Room spelt otherwise in a list */
test("a list says which rooms it brings to an examination that has others, and is entered with them", async () => {
  const list = "Number,Name,Room\nP001,Ani,Lab 2\nP002,Budi,Lab2\n";
  const answer = () => ({ ...NOTHING, entered: 2 });
  const { host, sent } = showCandidates([], answer, [roomWith("Lab 2", 0)]);
  await shownButton(host, LISTS.downloadEmpty);
  giveList(host, list, "SKB.csv");
  const enter = await shownButton(host, WORDS.list.enter(2));
  expect(host.textContent).toContain("1 new room: Lab2.");
  await userEvent.click(enter);
  await expect.poll(() => sent).toHaveLength(2);
  expect(sent[1]?.candidates).toEqual([
    { reference: "P001", name: "Ani", room: "Lab 2" },
    { reference: "P002", name: "Budi", room: "Lab2" },
  ]);

  // Where there is no room yet, each is new.
  const { host: ofNone } = showCandidates([], answer);
  await shownButton(ofNone, LISTS.downloadEmpty);
  giveList(ofNone, list, "SKB.csv");
  await shownButton(ofNone, WORDS.list.enter(2));
  expect(ofNone.textContent).not.toContain("new room");
});

/** platform/staff-interface/examinations#Rooms alike in a first list */
test("the rooms that a list writes in more than one way are named, the first time too, and none that stand there already", async () => {
  const alike = (...rooms: readonly string[]) =>
    WORDS.list.alikeRooms(
      new Intl.ListFormat("en").format(rooms.map((room) => `“${room}”`)),
    );
  const list =
    'Number,Name,Room\nP001,Ani,"Lab 06, hari 1"\nP002,Budi,"lab 06,  hari 1"\nP003,Citra,\u{645}\u{6CC}\u{200C}\u{631}\nP004,Dewi,\u{645}\u{6CC}\u{631}\nP005,Eka,Lab 07\n';
  const answer = () => ({ ...NOTHING, entered: 5 });
  const { host } = showCandidates([], answer);
  await shownButton(host, LISTS.downloadEmpty);
  giveList(host, list, "SKB.csv");
  await shownButton(host, WORDS.list.enter(5));
  expect(host.textContent).toContain(
    alike(
      "Lab 06, hari 1",
      "lab 06, hari 1",
      "\u{645}\u{6CC}\u{200C}\u{631}",
      "\u{645}\u{6CC}\u{631}",
    ),
  );

  const rooms = ["Lab 1", "lab 1", "Lab 07"].map((room) => roomWith(room, 0));
  const { host: ofSome } = showCandidates([], answer, rooms);
  await shownButton(ofSome, LISTS.downloadEmpty);
  giveList(
    ofSome,
    "Number,Name,Room\nP001,Ani,Lab 1\nP002,Budi,Lab07\nP003,Citra,Lab 07\n",
    "SKB.csv",
  );
  await shownButton(ofSome, WORDS.list.enter(5));
  expect(ofSome.textContent).toContain(alike("Lab 07", "Lab07"));
});

/** platform/staff-interface/examinations#Room of one's own not chosen */
test("a list that names no room enters each in that of the invigilator, and leaves whoever is entered where they are", async () => {
  const { host, sent } = showCandidates(
    [entryOf("P001", "Ani", { room: "Lab 2" })],
    () => ({ ...NOTHING, entered: 1, unchanged: 1, withdrawn: 1 }),
    [roomWith("Lab 2", 1)],
    NEEDS,
    INVIGILATOR_OF_LAB_2,
  );
  await shownButton(host, WORDS.list.download);
  giveList(host, "Number,Name\nP001,Ani\nP002,Budi\n", "SKB.csv");
  await expect
    .poll(() => sent.map(({ candidates }) => candidates))
    .toEqual([
      [
        { reference: "P001", name: "Ani" },
        { reference: "P002", name: "Budi", room: "Lab 2" },
      ],
    ]);
  await expect
    .poll(() => host.textContent)
    .toContain(WORDS.list.usualRoom("Lab 2"));
  expect(host.textContent).toContain(WORDS.list.stayWithdrawn(1));
});

/** platform/staff-interface/examinations#List longer than one request takes */
test("a list longer than a request takes is looked at whole before any of it is entered, each fault at its line", async () => {
  const { host, sent } = showCandidates([], ({ candidates }) =>
    candidates.length === 1000
      ? { ...NOTHING, entered: 1000 }
      : Response.json(
          ...refusal(422, "invalid_request", [
            { field: "/candidates/0/name", detail: "is not the name" },
          ]),
        ),
  );
  await shownButton(host, LISTS.downloadEmpty);
  const rows = Array.from(
    { length: 1001 },
    (_, place) => `P${String(place)},Candidate`,
  );
  giveList(host, ["Number,Name", ...rows].join("\n"), "SKB.csv");
  await expect
    .poll(() => faultsOf(host))
    .toEqual([["1002", LISTS.headings.name, "Candidate", WORDS.list.nameRule]]);
  expect(
    sent.map(({ candidates, preview }) => [candidates.length, preview]),
  ).toEqual([
    [1000, true],
    [1, true],
  ]);
});

/** platform/staff-interface/examinations#Two candidates without the score */
test("who has no score yet is counted and shown alone, in the list and in the file of it", async () => {
  const saved = savedFiles();
  const eka = entryOf("P005", "Eka");
  const { host } = showCandidates([ANI, CITRA, DIAN, eka]);
  const names = () =>
    [...host.querySelectorAll("li a")].map((link) => link.textContent);
  await expect.poll(names).toEqual(["Ani", "Citra", "Dian", "Eka"]);
  expect(host.textContent).toContain(
    `${WORDS.eachNeeds("Nilai SKD, from 0 to 550")} ${WORDS.eachChooses}`,
  );
  expect(host.querySelector("main mark, mark")?.textContent).toBe(
    WORDS.without(2, "Nilai SKD"),
  );
  await userEvent.click(buttonOf(host, WORDS.showThemOnly));
  await expect.poll(names).toEqual(["Citra", "Eka"]);
  press(buttonOf(host, WORDS.list.download));
  await expect.poll(() => saved).toHaveLength(1);
  expect(await cellsOf(saved[0])).toEqual([
    HEADINGS,
    ["P003", "Citra"],
    ["P005", "Eka"],
  ]);
  settle();
  await userEvent.click(buttonOf(host, WORDS.showEveryone));
  await expect.poll(names).toHaveLength(4);
});

/** platform/staff-interface/examinations#Two candidates without a part */
test("who has chosen no part of a test that has no other is counted and shown alone", async () => {
  const chosen = (...identifier: readonly string[]) => ({
    context_values: { CHOSEN: { list: { identifier } } },
  });
  const { host } = showCandidates(
    [ANI, entryOf("P002", "Budi", chosen()), CITRA, DIAN],
    undefined,
    [],
    {
      scores: [],
      parts: [{ identifier: "PSI", title: "Psikotes", variable: "CHOSEN" }],
      every_part_chosen: true,
    },
  );
  const names = () =>
    [...host.querySelectorAll("li a")].map((link) => link.textContent);
  await expect.poll(names).toEqual(["Ani", "Budi", "Citra", "Dian"]);
  expect(host.querySelector("mark")?.textContent).toBe(WORDS.withoutPart(2));
  await userEvent.click(buttonOf(host, WORDS.showThemOnly));
  await expect.poll(names).toEqual(["Budi", "Citra"]);
});
