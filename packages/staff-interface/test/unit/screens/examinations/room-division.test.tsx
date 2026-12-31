import type { ExaminationInFull } from "@provatia/platform-client";
import { page, userEvent } from "vitest/browser";
import { expect, test, vi } from "vitest";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ExaminationCandidates } from "../../../../src/screens/examinations/candidates.tsx";
import { ExaminationScreen } from "../../../../src/screens/examinations/examination.tsx";
import { RoomDivision } from "../../../../src/screens/examinations/rooms/division.tsx";
import {
  type Room,
  sharesOf,
} from "../../../../src/screens/examinations/rooms/rooms.ts";
import { Toasts } from "../../../../src/toast.tsx";
import { answerRequests, refused, showScreen } from "../../../support.tsx";
import {
  absentEntry,
  COORDINATOR,
  DRAFT,
  holdClock,
  roomWith,
} from "./support.ts";

const WORDS = EXAMINATIONS.rooms;

/** 60 candidates without a room, and three rooms. */
const MARS: ExaminationInFull = {
  ...DRAFT,
  state: "published",
  entries: 60,
  rooms: ["Lab 1", "Lab 2", "Lab 3"].map((name) => roomWith(name, 0)),
  without_room: { entries: 60, without_attempt: 60 },
};

/** The field of the number of candidates for `room`. */
function shareOf(room: string) {
  return page.getByRole("textbox", { name: WORDS.shareOf(room) });
}

/** The numbers that the rooms are given, as their fields hold them. */
function shares(): readonly string[] {
  return page
    .getByRole("textbox")
    .elements()
    .map((field) => (field as HTMLInputElement).value);
}

/**
 * Answers for `examination`, and each division with what `divide` gives for
 * its body; returns the divisions asked for.
 */
function answerFor(
  examination: () => ExaminationInFull,
  divide: () => unknown,
): unknown[] {
  const asked: unknown[] = [];
  answerRequests((_, body) => {
    if (body === undefined) {
      return examination();
    }
    asked.push(JSON.parse(body));
    return divide();
  });
  return asked;
}

/** platform/staff-interface/examinations#Sixty candidates in three rooms */
test("the candidates without a room are divided evenly at one press", async () => {
  holdClock();
  const asked = answerFor(
    () => MARS,
    () => ({ changed: 60, left: 0 }),
  );
  const { host } = showScreen(
    <Toasts>
      <RoomDivision id="exm_1" />
    </Toasts>,
  );
  await expect.poll(shares).toEqual(["20", "20", "20"]);
  expect(host.textContent).toContain(WORDS.inOrder(60));
  expect(host.textContent).toContain(WORDS.everyonePlaced);

  await userEvent.click(page.getByRole("button", { name: WORDS.divide(60) }));

  await expect
    .poll(() => `${window.location.pathname}${window.location.search}`)
    .toBe("/examinations/exm_1/rooms?printed=");
  expect(asked).toEqual([
    {
      from: null,
      to: [
        { room: "Lab 1", entries: 20 },
        { room: "Lab 2", entries: 20 },
        { room: "Lab 3", entries: 20 },
      ],
    },
  ]);
  expect(host.textContent).toContain(WORDS.divided(60, 0, undefined));
});

/** platform/staff-interface/examinations#Room with fewer seats */
test("the rooms not typed for share the rest, and who stays without a room is said", async () => {
  holdClock();
  const asked = answerFor(
    () => MARS,
    () => ({ changed: 55, left: 5 }),
  );
  const { host } = showScreen(<RoomDivision id="exm_1" />);
  await expect.poll(shares).toEqual(["20", "20", "20"]);

  await shareOf("Lab 3").fill("15");
  expect(shares()).toEqual(["23", "22", "15"]);
  expect(host.querySelector("[role=status]")?.textContent).toBe(
    WORDS.everyonePlaced,
  );
  await shareOf("Lab 1").fill("20");
  expect(shares()).toEqual(["20", "25", "15"]);
  await shareOf("Lab 2").fill("20");
  expect(host.querySelector("[role=status]")?.textContent).toBe(
    WORDS.stay(5, undefined),
  );
  await userEvent.click(page.getByRole("button", { name: WORDS.divide(55) }));

  await expect.poll(() => asked).toHaveLength(1);
  expect(asked[0]).toEqual({
    from: null,
    to: [
      { room: "Lab 1", entries: 20 },
      { room: "Lab 2", entries: 20 },
      { room: "Lab 3", entries: 15 },
    ],
  });
});

test("more than there are, and what is no number, are refused beside the room typed last, and nothing is sent", async () => {
  holdClock();
  const asked = answerFor(
    () => MARS,
    () => ({ changed: 60, left: 0 }),
  );
  const { host } = showScreen(<RoomDivision id="exm_1" />);
  await expect.poll(shares).toHaveLength(3);
  /** Where the field of Lab 1 ends. */
  const end = () => shareOf("Lab 1").element().getBoundingClientRect().right;
  const before = end();

  await shareOf("Lab 3").fill("30");
  await shareOf("Lab 1").fill("40");
  expect(shares()).toEqual(["40", "0", "30"]);
  expect(host.querySelector("[role=status]")?.textContent).toBe(
    WORDS.tooMany(10),
  );
  await userEvent.keyboard("{Enter}");
  await expect
    .element(shareOf("Lab 1"))
    .toHaveAccessibleDescription(WORDS.shareRule(60));
  await expect.element(shareOf("Lab 1")).toHaveFocus();
  expect(end()).toBe(before);
  await expect
    .element(shareOf("Lab 3"))
    .not.toHaveAccessibleDescription(WORDS.shareRule(60));

  await shareOf("Lab 1").fill("30");
  await shareOf("Lab 2").fill("two");
  await userEvent.keyboard("{Enter}");
  await expect
    .element(shareOf("Lab 2"))
    .toHaveAccessibleDescription(WORDS.shareRule(60));
  expect(asked).toEqual([]);
});

/** platform/staff-interface/examinations#Divided by a colleague meanwhile */
test("a division of more than are left gives nobody a room, says so, and shows the numbers of those who are", async () => {
  holdClock();
  let held = MARS;
  answerFor(
    () => held,
    () => {
      held = {
        ...MARS,
        rooms: MARS.rooms.map(({ name }) => roomWith(name, 16)),
        without_room: { entries: 12, without_attempt: 12 },
      };
      return refused(409, "too_few_entries");
    },
  );
  const { host } = showScreen(<RoomDivision id="exm_1" />);
  await userEvent.click(page.getByRole("button", { name: WORDS.divide(60) }));

  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toContain(WORDS.tooFewLeft);
  await expect.poll(shares).toEqual(["4", "4", "4"]);
  await expect
    .element(page.getByRole("button", { name: WORDS.divide(12) }))
    .toBeVisible();
});

/** platform/staff-interface/examinations#Room renamed by a colleague meanwhile */
test("a division among rooms of which one has another name since gives nobody a room, shows it, and keeps the number typed", async () => {
  holdClock();
  let first = "Lab 1";
  const asked: unknown[] = [];
  answerRequests((_, body, headers) => {
    const tag = JSON.stringify(first);
    if (body === undefined) {
      const rooms = [first, "Lab 2", "Lab 3"].map((name) => roomWith(name, 0));
      return Response.json({ ...MARS, rooms }, { headers: { etag: tag } });
    }
    if (headers.get("if-match") !== tag) {
      return refused(412, "precondition_failed");
    }
    asked.push(JSON.parse(body));
    return { changed: 60, left: 0 };
  });
  const { host } = showScreen(<RoomDivision id="exm_1" />);
  await shareOf("Lab 3").fill("15");
  first = "Lab 1A";
  const divide = page.getByRole("button", { name: WORDS.divide(60) });
  await userEvent.click(divide);

  await expect.element(shareOf("Lab 1A")).toHaveValue("23");
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toContain(ENGLISH.problems.precondition_failed);
  expect(shares()).toEqual(["23", "22", "15"]);
  expect(asked).toEqual([]);

  await userEvent.click(divide);
  await expect.poll(() => asked).toHaveLength(1);
  expect(asked[0]).toEqual({
    from: null,
    to: [
      { room: "Lab 1A", entries: 23 },
      { room: "Lab 2", entries: 22 },
      { room: "Lab 3", entries: 15 },
    ],
  });
});

/** platform/staff-interface/examinations#Session cancelled on its page */
test("the candidates of a room that is not used are divided among the others, and who has begun stays", async () => {
  holdClock();
  window.history.replaceState(null, "", "/room-division?from=Bandung+2");
  const asked = answerFor(
    () => ({
      ...MARS,
      rooms: [
        roomWith("Bandung 1", 20),
        { name: "Bandung 2", entries: 176, without_attempt: 174 },
        roomWith("Bandung 3", 0),
      ],
      without_room: { entries: 0, without_attempt: 0 },
    }),
    () => ({ changed: 174, left: 2 }),
  );
  const { host } = showScreen(
    <Toasts>
      <RoomDivision id="exm_1" />
    </Toasts>,
  );
  await expect.poll(shares).toEqual(["87", "87"]);
  expect(host.querySelector("h1")?.textContent).toBe(
    WORDS.divisionOf("Bandung 2"),
  );
  expect(host.textContent).toContain(WORDS.begun(2, "Bandung 2"));

  await userEvent.click(page.getByRole("button", { name: WORDS.divide(174) }));

  await expect
    .poll(() => `${window.location.pathname}${window.location.search}`)
    .toBe("/examinations/exm_1/rooms?printed=Bandung+2");
  expect(asked).toEqual([
    {
      from: "Bandung 2",
      to: [
        { room: "Bandung 1", entries: 87 },
        { room: "Bandung 3", entries: 87 },
      ],
    },
  ]);
  expect(host.textContent).toContain(WORDS.divided(174, 2, "Bandung 2"));
});

test("a division whose answer was lost is sent once more, and says to how many it gave a room", async () => {
  holdClock();
  const keys: (string | null)[] = [];
  answerRequests((_, body, headers) => {
    if (body === undefined) {
      return MARS;
    }
    keys.push(headers.get("idempotency-key"));
    return keys.length === 1
      ? Promise.reject(new TypeError("Failed to fetch"))
      : { changed: 0, left: 0 };
  });
  const { host } = showScreen(
    <Toasts>
      <RoomDivision id="exm_1" />
    </Toasts>,
  );
  const divide = page.getByRole("button", { name: WORDS.divide(60) });
  await userEvent.click(divide);
  await expect.poll(() => host.querySelector("[role=alert]")).not.toBeNull();
  await userEvent.click(divide);

  await expect
    .poll(() => host.textContent)
    .toContain(WORDS.divided(60, 0, undefined));
  expect(keys).toHaveLength(2);
  expect(keys[1]).toBe(keys[0]);
});

/** platform/staff-interface/examinations#Candidates who come later */
test("the page of the examination and the list of its candidates lead those who came later to their division", async () => {
  holdClock();
  const held: ExaminationInFull = {
    ...MARS,
    entries: 72,
    rooms: MARS.rooms.map(({ name }) => roomWith(name, 20)),
    without_room: { entries: 12, without_attempt: 12 },
  };
  answerRequests((path) =>
    path.includes("/entries")
      ? { data: [absentEntry("Ani")] }
      : path.includes("/groups")
        ? { data: [] }
        : held,
  );
  const me = {
    ...COORDINATOR,
    assignments: [{ examination: "exm_1", room: null }],
  };
  for (const screen of [
    <ExaminationScreen key="page" id="exm_1" me={me} />,
    <ExaminationCandidates key="list" id="exm_1" me={me} />,
  ]) {
    const { show } = showScreen(screen);
    await expect
      .element(page.getByText(WORDS.withoutRoom(12)))
      .toBeInTheDocument();
    await expect
      .element(page.getByRole("link", { name: WORDS.divide(12) }))
      .toHaveAttribute("href", "/examinations/exm_1/room-division");
    show(null);
  }
});

test("the page says why nobody can be divided", async () => {
  holdClock();
  let held: ExaminationInFull = {
    ...MARS,
    without_room: { entries: 2, without_attempt: 0 },
  };
  answerFor(
    () => held,
    () => ({}),
  );
  const { host, show } = showScreen(<RoomDivision key="begun" id="exm_1" />);
  await expect.poll(() => host.textContent).toContain(WORDS.nobodyLeft);
  expect(host.textContent).toContain(WORDS.begun(2, undefined));

  held = MARS;
  vi.setSystemTime(new Date(MARS.closes_at));
  show(<RoomDivision key="over" id="exm_1" />);
  await expect.poll(() => host.textContent).toContain(WORDS.noRoomLeft);
});

test("each candidate is given one room, however many rooms and candidates there are, and as they are typed", () => {
  const rooms = (count: number): readonly Room[] =>
    Array.from({ length: count }, (_, place) => ({
      name: place === 0 ? "constructor" : `Lab ${String(place)}`,
      isTimed: false,
      opens_at: MARS.opens_at,
      closes_at: MARS.closes_at,
      candidates: 0,
      staff: [],
    }));
  expect(sharesOf(5_000, rooms(200), new Map())).toEqual(Array(200).fill(25));
  expect(sharesOf(2, rooms(3), new Map())).toEqual([1, 1, 0]);
  expect(sharesOf(0, rooms(2), new Map())).toEqual([0, 0]);
  expect(sharesOf(7, rooms(1), new Map())).toEqual([7]);
  for (const typed of [0, 1, 7, 60]) {
    const shares = sharesOf(60, rooms(4), new Map([["Lab 2", typed]]));
    expect(shares[2]).toBe(typed);
    expect(shares.reduce((sum, share) => sum + share, 0)).toBe(60);
    const others = shares.filter((_, place) => place !== 2);
    expect(Math.max(...others) - Math.min(...others)).toBeLessThanOrEqual(1);
  }
});
