/** The absent of a closed examination, entered in another. */
import type {
  AddedEntries,
  Entry,
  ExaminationInFull,
  ListedExamination,
  Me,
} from "@provatia/platform-client";
import { expect, onTestFinished, test, vi } from "vitest";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { AbsentCandidates } from "../../../../src/screens/examinations/absent.tsx";
import { ExaminationScreen } from "../../../../src/screens/examinations/examination.tsx";
import { shownMoment } from "../../../../src/time/shown.ts";
import { Toasts } from "../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  press,
  shownButton,
  showScreen,
} from "../../../support.tsx";
import {
  absentEntry,
  COORDINATOR,
  DRAFT,
  issued,
  listed,
  roomWith,
} from "./support.ts";

const WORDS = EXAMINATIONS.absences;
const CODES = EXAMINATIONS.examinations;

/** The first examination, closed. */
const CLOSED: ExaminationInFull = {
  ...DRAFT,
  title: "Mathematics",
  state: "closed",
  entries: 32,
  entries_not_taken: 3,
};

const ABSENT = ["Dimas", "Eka", "Mega"].map((name) => absentEntry(name));

/** The make-up examination, of the same test, and one of another test. */
const MAKE_UP = listed("Make-up", 20, { test_title: "Mathematics, form B" });
const PHYSICS = listed("Physics", 18, { test: "tst_2", test_title: "Physics" });

/** The coordinator who created the make-up examination. */
const ITS_COORDINATOR: Me = {
  ...COORDINATOR,
  assignments: [{ examination: MAKE_UP.id, room: null }],
};

/** What a request to enter the absent has asked for. */
interface Asked {
  readonly path: string;
  readonly body: unknown;
  readonly key: string | null;
}

/**
 * Shows the screen of the absent as the platform answers it, where `absent`
 * never entered their code and `refused` were not admitted, the examinations
 * open are `open`, and the make-up examination has `rooms`, and the entering
 * is answered by `enter`.
 */
function showAbsent({
  absent = ABSENT,
  refused = [],
  open = [PHYSICS, MAKE_UP],
  already = [],
  rooms = [],
  makeUp = {},
  leftOut = [],
  takingAlong = [],
  needs = { scores: [], parts: [] },
  enter = () => ({ added: [] }),
  me = ITS_COORDINATOR,
}: {
  readonly absent?: readonly object[];
  readonly refused?: readonly object[];
  readonly open?: readonly object[];
  /** Who of the absent has an entry in the make-up examination. */
  readonly already?: readonly object[];
  readonly rooms?: readonly string[];
  readonly makeUp?: Partial<ExaminationInFull>;
  /** What the test there does not take. */
  readonly leftOut?: AddedEntries["left_out"];
  /** What the entries there would state. */
  readonly takingAlong?: readonly Partial<Entry>[];
  /** What the test they were absent from needs of each candidate. */
  readonly needs?: ExaminationInFull["candidate_needs"];
  readonly enter?: (sent: number) => unknown;
  readonly me?: Me;
} = {}): { readonly host: HTMLElement; readonly asked: readonly Asked[] } {
  vi.useFakeTimers({ toFake: ["Date"], now: new Date(2027, 0, 12, 8) });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  const inRooms = rooms.map((name) => roomWith(name, 1));
  const asked: Asked[] = [];
  answerRequests((path, body, headers) => {
    if (body !== undefined) {
      const sent = JSON.parse(body) as object;
      if ("preview" in sent) {
        return { added: takingAlong, left_out: leftOut };
      }
      asked.push({ path, body: sent, key: headers.get("idempotency-key") });
      return enter(asked.length);
    }
    if (path.includes("absent_from=")) {
      return { data: path.includes(`/${MAKE_UP.id}/`) ? already : absent };
    }
    if (path.includes("/entries?")) {
      return { data: path.includes("refused") ? refused : absent };
    }
    if (path.includes("state=")) {
      return { data: path.includes("published") ? open : [] };
    }
    if (path.startsWith("/v1/tests/")) {
      return { timed_units: [{ identifier: "P1", title: "Mathematics" }] };
    }
    return path.endsWith(MAKE_UP.id)
      ? { ...CLOSED, ...MAKE_UP, rooms: inRooms, ...makeUp }
      : { ...CLOSED, candidate_needs: needs };
  });
  const { host } = showScreen(
    <Toasts>
      <AbsentCandidates id={CLOSED.id} me={me} />
    </Toasts>,
  );
  return { host, asked };
}

/** The name of the button that enters `count` in what is called `name`. */
function entering(count: number, name: string): string {
  return CODES.ofExamination(WORDS.enterCount(count), name);
}

/**
 * `ABSENT` as entered in the make-up examination, each with a code: the
 * platform's answer names no candidate.
 */
const ADDED = ABSENT.map((entry, place) => ({
  ...entry,
  id: `ent_new_${String(place)}`,
  name: undefined,
  reference: undefined,
  room: "Lab 2",
  entry_number: 7 + place,
  ...issued(`AAAABBBBCCC${String(place)}`),
}));

/** When `examination` opens, as the screens say it. */
const opening = ({ opens_at: opens }: ListedExamination) =>
  shownMoment(opens, "en");

const headingOf = (host: HTMLElement) => host.querySelector("h1")?.textContent;

/** Rina, who waited to be admitted when the examination closed. */
const NOT_ADMITTED = absentEntry("Rina", { state: "refused" });

/** platform/staff-interface/examinations#Three who did not take it */
test("a closed examination says how many did not take it, and names the first ten", async () => {
  const many = Array.from({ length: 10 }, (_, place) =>
    absentEntry(`Candidate ${String(place)}`),
  );
  const show = (examination: ExaminationInFull, absent: readonly object[]) => {
    const asked = answerRequests((path) =>
      path.includes("/entries?")
        ? { data: path.includes("refused") ? [NOT_ADMITTED] : absent }
        : examination,
    );
    const { host } = showScreen(
      <ExaminationScreen id={CLOSED.id} me={COORDINATOR} />,
    );
    return { host, asked };
  };

  const { host, asked } = show(CLOSED, ABSENT.slice(1));
  await expect.poll(() => host.textContent).toContain("Eka, Mega, and Rina");
  expect(host.textContent).toContain(WORDS.count(3));
  expect(asked().filter((path) => path.includes("/entries"))).toEqual([
    "/v1/examinations/exm_1/entries?state=absent&limit=10",
    "/v1/examinations/exm_1/entries?state=refused&limit=10",
  ]);
  expect(host.querySelector(`a[href$="/absent"]`)?.textContent).toBe(
    WORDS.enter,
  );

  const large = show({ ...CLOSED, entries_not_taken: 22 }, many).host;
  await expect
    .poll(() => large.textContent)
    .toContain(`Candidate 9, and ${WORDS.others(12)}`);
});

/** platform/staff-interface/examinations#One who waited when it closed */
test("whoever entered the code and was not admitted is entered with the others, and told apart", async () => {
  const { host, asked } = showAbsent({
    refused: [NOT_ADMITTED],
    enter: () => ({ added: ADDED }),
  });
  await shownButton(host, entering(4, MAKE_UP.title));
  expect(
    Array.from(host.querySelectorAll("[type=checkbox]"), (box) => {
      const described = box.getAttribute("aria-describedby") ?? "";
      return document.getElementById(described)?.textContent;
    }),
  ).toEqual([
    "2027-Dimas",
    "2027-Eka",
    "2027-Mega",
    `2027-Rina. ${WORDS.notAdmitted}`,
  ]);

  press(buttonOf(host, entering(4, MAKE_UP.title)));
  await expect.poll(() => asked).toHaveLength(1);
  expect(asked[0]?.body).toMatchObject({
    candidate_records: ["cnd_Dimas", "cnd_Eka", "cnd_Mega", "cnd_Rina"],
  });
});

/** platform/staff-interface/examinations#Make-up examination among those of a term */
test("the absent choose first among the examinations of the same test, each told by its day and test, and none that has passed", async () => {
  const later = listed("Second make-up", 28);
  const { host } = showAbsent({
    open: [listed("Forgotten", 4), PHYSICS, later, MAKE_UP],
  });
  await shownButton(host, entering(3, MAKE_UP.title));

  const rows = host.querySelectorAll(".provatia-row-text");
  expect([...rows].map((row) => row.textContent)).toEqual([
    `Make-up${opening(MAKE_UP)}. ${CODES.testNamed("Mathematics, form B")}`,
    `Second make-up${opening(later)}.`,
    `Physics${opening(PHYSICS)}. ${CODES.testNamed("Physics")}`,
  ]);
  expect(host.querySelectorAll("[data-variant=primary]")).toHaveLength(1);
  expect(buttonOf(host, entering(3, MAKE_UP.title)).dataset["variant"]).toBe(
    "primary",
  );
});

/** platform/staff-interface/examinations#Two entered in a make-up examination before */
test("who of the absent a colleague entered in a make-up examination is named beside it, and nobody beside an examination of another test", async () => {
  const [dimas, ...others] = ABSENT;
  const { host } = showAbsent({
    already: [{ ...dimas, state: "withdrawn" }, ...others],
  });
  await expect
    .poll(() => host.textContent)
    .toContain(WORDS.alreadyIn("Eka and Mega"));

  const rows = [...host.querySelectorAll(".provatia-row-text")];
  expect(rows.map((row) => row.querySelector("p")?.textContent)).toEqual([
    WORDS.alreadyIn("Eka and Mega"),
    undefined,
  ]);
});

/** platform/staff-interface/examinations#What the other test does not take told first */
test("what the test there does not take is named before the absent are entered, whichever room is chosen", async () => {
  const { host, asked } = showAbsent({
    open: [MAKE_UP],
    rooms: ["Lab 2", "Lab 3"],
    leftOut: [
      { field: "/context_values/SUBJECTS", entries: 3 },
      { field: "/outcomes/SKD", entries: 1 },
    ],
    needs: {
      parts: [
        { identifier: "MTK", title: "Mathematics", variable: "SUBJECTS" },
      ],
      scores: [
        { identifier: "SKD", label: "First stage", number_type: "float" },
      ],
    },
    enter: () => ({ added: ADDED, left_out: [] }),
  });
  press(await shownButton(host, entering(3, MAKE_UP.title)));
  press(await shownButton(host, entering(3, "Lab 2")));

  const { of, title } = EXAMINATIONS.leftOut;
  const { chosenParts } = EXAMINATIONS.examinations;
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toContain(title(MAKE_UP.title));
  expect(host.textContent).toContain(of(chosenParts, 3));
  expect(host.textContent).toContain(of("First stage", 1));
  expect(asked).toEqual([]);

  press(buttonOf(host, entering(3, "Lab 3")));
  await expect.poll(() => host.textContent).toContain("Eka");
  await expect.poll(() => asked).toHaveLength(1);
  expect(asked[0]?.body).toMatchObject({ room: "Lab 3" });
});

/** platform/staff-interface/examinations#Time of their own at a make-up examination */
test("a time of their own that the absent take along is named before they are entered", async () => {
  const { host, asked } = showAbsent({
    open: [MAKE_UP],
    takingAlong: [{ additional_seconds: { P1: 600 } }, {}, {}],
    enter: () => ({ added: ADDED, left_out: [] }),
  });
  press(await shownButton(host, entering(3, MAKE_UP.title)));

  const { brought, of, time, timeOf, title } = EXAMINATIONS.leftOut;
  const alert = () => host.querySelector("[role=alert]")?.textContent;
  await expect.poll(alert).toContain(brought(MAKE_UP.title));
  await expect
    .poll(alert)
    .toContain(of(timeOf(time("Mathematics"), "10 minutes"), 1));
  expect(alert()).not.toContain(title(MAKE_UP.title));
  expect(asked).toEqual([]);

  press(buttonOf(host, entering(3, MAKE_UP.title)));
  await expect.poll(() => asked).toHaveLength(1);
});

/** platform/staff-interface/examinations#Absent of two examinations of one test */
/** platform/staff-interface/examinations#Make-up examination for three */
/** platform/staff-interface/examinations#Codes of those entered */
test("the absent chosen are entered at once in the only room, and each has a new code to hand over", async () => {
  const printed = vi.spyOn(window, "print").mockReturnValue(undefined);
  onTestFinished(() => printed.mockRestore());
  const { host, asked } = showAbsent({
    rooms: ["Lab 2"],
    enter: () => ({ added: ADDED.slice(1) }),
  });
  await shownButton(host, entering(3, MAKE_UP.title));
  host.querySelector<HTMLElement>("[type=checkbox]")?.click();
  press(await shownButton(host, entering(2, MAKE_UP.title)));

  await expect
    .poll(() => headingOf(host))
    .toBe(WORDS.entered(2, "", MAKE_UP.title));
  expect(asked).toMatchObject([
    {
      path: `/v1/examinations/${MAKE_UP.id}/entries`,
      body: {
        candidate_records: ["cnd_Eka", "cnd_Mega"],
        room: "Lab 2",
        take_along_from: CLOSED.id,
      },
    },
  ]);
  expect(host.querySelector(".staff-lead")?.textContent).toBe(
    `${opening(MAKE_UP)}, Lab 2. ${WORDS.stays(CLOSED.title)}`,
  );
  const rows = host.querySelectorAll(".provatia-row");
  expect([...rows].map((row) => row.textContent)).toEqual([
    `EkaAAAA BBBB CCC1${ENGLISH.handover.copyLink}`,
    `MegaAAAA BBBB CCC2${ENGLISH.handover.copyLink}`,
  ]);
  const slips = host.querySelectorAll(".staff-slips li");
  expect([...slips].map((slip) => slip.textContent)).toEqual([
    expect.stringContaining("Eka2027-EkaRoom Lab 2Make-up"),
    expect.stringContaining("Mega2027-MegaRoom Lab 2Make-up"),
  ]);
  press(buttonOf(host, CODES.printSlips(2)));
  await expect.poll(() => printed).toHaveBeenCalledOnce();
});

/** platform/staff-interface/examinations#Make-up examination in two rooms */
test("of several rooms one is asked for before anybody is entered", async () => {
  const from = (hour: number) => ({
    opens_at: new Date(2027, 0, 20, hour).toISOString(),
    closes_at: new Date(2027, 0, 20, hour, 30).toISOString(),
  });
  const { host, asked } = showAbsent({
    makeUp: {
      ...from(8),
      rooms: [roomWith("Lab 2", 0, from(8)), roomWith("Lab 3", 0, from(13))],
    },
    enter: () => ({ added: ADDED }),
  });
  press(await shownButton(host, entering(3, MAKE_UP.title)));

  const inLab3 = await shownButton(host, entering(3, "Lab 3"));
  expect(headingOf(host)).toBe(WORDS.whichRoom(MAKE_UP.title));
  expect(inLab3.closest("li")?.textContent).toContain("13:00 – 13:30");
  expect(asked).toEqual([]);
  press(inLab3);

  await expect.poll(() => asked).toHaveLength(1);
  expect(asked[0]?.body).toMatchObject({ room: "Lab 3" });
});

test("of several rooms only those that one is assigned to are offered, and whoever is to none reads who assigns them", async () => {
  const roomsFor = async (...own: readonly string[]) => {
    const { host } = showAbsent({
      rooms: ["Lab 2", "Lab 3"],
      me: {
        ...COORDINATOR,
        assignments: own.map((room) => ({ examination: MAKE_UP.id, room })),
      },
    });
    press(await shownButton(host, entering(3, MAKE_UP.title)));
    await shownButton(host, entering(3, "Lab 3"));
    return {
      rooms: ["Lab 2", "Lab 3"].filter((room) =>
        host.textContent.includes(room),
      ),
      told: host.querySelector("[role=alert]")?.textContent,
    };
  };
  expect(await roomsFor("Lab 3")).toEqual({
    rooms: ["Lab 3"],
    told: undefined,
  });
  expect(await roomsFor()).toEqual({
    rooms: ["Lab 2", "Lab 3"],
    told: EXAMINATIONS.moves.toBeAssigned(MAKE_UP.title),
  });
});

/** platform/staff-interface/actions#Absent entered over a connection that ends */
test("the absent of whom a part is entered as the connection ends are said to be, beside why", async () => {
  const absent = Array.from({ length: 1_002 }, (_, place) =>
    absentEntry(`Candidate ${String(place)}`),
  );
  const { host, asked } = showAbsent({
    absent,
    enter: (sent) =>
      sent === 1
        ? { added: absent.slice(0, 1_000) }
        : Promise.reject(new TypeError("Failed to fetch")),
  });

  press(await shownButton(host, entering(1_002, MAKE_UP.title)));

  await expect
    .poll(() => host.querySelector(".staff-toast")?.textContent)
    .toBe("1,000 candidates entered.");
  expect(host.textContent).toContain(ENGLISH.unavailable);
  expect(asked).toHaveLength(2);
});

/** platform/staff-interface/examinations#Answer lost on the way */
test("the absent entered twice, since the first answer was lost, are led to their codes", async () => {
  const { host, asked } = showAbsent({
    enter: (sent) =>
      sent === 1
        ? Promise.reject(new TypeError("Failed to fetch"))
        : {
            added: ADDED.map((entry) => ({ ...entry, access_code: undefined })),
          },
  });
  press(await shownButton(host, entering(3, MAKE_UP.title)));
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBeDefined();
  press(buttonOf(host, entering(3, MAKE_UP.title)));

  await expect
    .poll(() => headingOf(host))
    .toBe(WORDS.entered(3, "", MAKE_UP.title));
  expect(asked).toHaveLength(2);
  expect(asked[1]?.key).toBe(asked[0]?.key);
  expect(host.textContent).toContain(CODES.codesWithOthers);
  const link = host.querySelector("a[data-variant=primary]");
  expect(link?.textContent).toBe(CODES.openExamination(MAKE_UP.title));
  expect(host.querySelector(".staff-slips")).toBeNull();
});

/** platform/staff-interface/examinations#Make-up examination not published */
test("those entered in a draft, and those it had before, are told of without a code", async () => {
  const { host } = showAbsent({
    makeUp: { state: "draft" },
    enter: () => ({ added: [{ ...ADDED[0], access_code: undefined }] }),
  });
  press(await shownButton(host, entering(3, MAKE_UP.title)));

  await expect
    .poll(() => headingOf(host))
    .toBe(WORDS.entered(1, "Dimas", MAKE_UP.title));
  expect(host.textContent).toContain(
    `${CODES.codesOncePublished} ${CODES.alreadyThere(2)}`,
  );
});

test("more than ten absent are counted before they are listed, and none chosen are entered nowhere", async () => {
  const { host } = showAbsent({
    absent: Array.from({ length: 11 }, (_, place) =>
      absentEntry(`Candidate ${String(place)}`),
    ),
  });
  await shownButton(host, entering(11, MAKE_UP.title));
  const summary = () => host.querySelector("summary")?.textContent;
  expect(summary()).toBe(WORDS.chosenOf(11, 11));

  for (const box of host.querySelectorAll<HTMLElement>("[type=checkbox]")) {
    box.click();
    await expect.poll(() => (box as HTMLInputElement).checked).toBe(false);
  }
  expect(summary()).toBe(WORDS.chosenOf(0, 11));
  expect(buttonOf(host, entering(0, MAKE_UP.title))).toHaveProperty(
    "disabled",
    true,
  );
});

test("without another examination, creating one is what the absent need", async () => {
  const { host } = showAbsent({ open: [] });
  await expect.poll(() => host.textContent).toContain(WORDS.noOther);
  const create = host.querySelector("a[data-variant=primary]");
  expect(create?.getAttribute("href")).toBe("/examinations/new?absent=exm_1");
});
