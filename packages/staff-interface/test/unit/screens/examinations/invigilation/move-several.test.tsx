/** Candidates whose test is open, moved to another examination at once. */
import type { AddedEntries, ObservedEntry } from "@provatia/platform-client";
import { beforeEach, expect, onTestFinished, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH } from "../../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { MoveCandidatesScreen } from "../../../../../src/screens/examinations/invigilation/move-several.tsx";
import { shownClock, shownDay } from "../../../../../src/time/shown.ts";
import { Toasts } from "../../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  heldAnswer,
  press,
  refused,
  shownButton,
  showScreen,
} from "../../../../support.tsx";
import {
  absentEntry,
  choose,
  COORDINATOR,
  DRAFT,
  holdClock,
  issued,
  listed,
} from "../support.ts";

const WORDS = EXAMINATIONS.moves;
const CODES = EXAMINATIONS.examinations;
const MAKE_UP = listed("Make-up", 20);
const REPEAT = listed("Repeat", 27);
const REASON = "Power cut, 09:10";

beforeEach(holdClock);

/** The candidate `name`, who has `seconds` left in the test they have open. */
function observed(
  name: string,
  state: "suspended" | "in_progress",
  seconds: number,
): ObservedEntry {
  return {
    id: `ent_${name}`,
    candidate_record: `cnd_${name}`,
    name,
    room: "Lab 2",
    state: "admitted",
    attempt: {
      id: `att_${name}`,
      state,
      break_held: false,
      cut_short: false,
      items_presented: 12,
      items_responded: 7,
      remaining_times: [{ identifier: "physics", seconds }],
      seconds_left: seconds,
    },
  };
}

const ANI = observed("Ani", "suspended", 2400);
const BUDI = observed("Budi", "suspended", 3130);
const CITRA = observed("Citra", "in_progress", 1860);

/** What a request to move a candidate has asked for. */
interface Asked {
  readonly path: string;
  readonly body: unknown;
  readonly key: string | null;
}

/**
 * Shows the move of those of "Lab 2" whose test is open, as the platform
 * answers it: nothing is heard of `cutOff`, `waiting` wait for admission, `leftOut` says what the test there
 * does not take, and `move` answers the request to move a candidate.
 */
function showMoves({
  paused = [ANI, BUDI],
  cutOff = [],
  waiting = [],
  leftOut = [],
  move = (name) => ({
    added: absentEntry(name, {
      id: `ent_new_${name}`,
      ...issued(`AAAABBBB${name.slice(0, 3).toUpperCase()}2`),
    }),
    left_out: leftOut.map((left) => ({ ...left, entries: 1 })),
  }),
}: {
  readonly paused?: readonly ObservedEntry[];
  readonly cutOff?: readonly ObservedEntry[];
  readonly waiting?: readonly ObservedEntry[];
  readonly leftOut?: AddedEntries["left_out"];
  readonly move?: (name: string, sent: number) => unknown;
} = {}): {
  readonly host: HTMLElement;
  readonly asked: readonly Asked[];
  readonly paths: () => readonly string[];
} {
  const address = window.location.href;
  window.history.replaceState(null, "", "?room=Lab+2");
  onTestFinished(() => {
    window.history.replaceState(null, "", address);
  });
  const asked: Asked[] = [];
  const standing: Readonly<Record<string, readonly ObservedEntry[]>> = {
    suspended: paused,
    cut_off: cutOff,
    writing: [CITRA],
    waiting,
  };
  const paths = answerRequests((path, body, headers) => {
    const name = /ent_(\w+)/.exec(path)?.[1] ?? "";
    if (body !== undefined) {
      const sent = JSON.parse(body) as object;
      if ("preview" in sent) {
        return { added: [], left_out: leftOut };
      }
      asked.push({ path, body: sent, key: headers.get("idempotency-key") });
      return move(name, asked.length);
    }
    const { searchParams, pathname } = new URL(path, window.location.href);
    if (pathname.endsWith("/exm_1/observation")) {
      return { data: standing[searchParams.get("standing") ?? ""] ?? [] };
    }
    if (pathname.startsWith("/v1/tests/")) {
      return { timed_units: [{ identifier: "P1", title: "Mathematics" }] };
    }
    return path.includes("state=")
      ? { data: path.includes("published") ? [MAKE_UP, REPEAT] : [] }
      : {
          ...DRAFT,
          ...[MAKE_UP, REPEAT].find(({ id }) => path.endsWith(id)),
        };
  });
  const { host } = showScreen(
    <Toasts>
      <MoveCandidatesScreen id="exm_1" me={COORDINATOR} />
    </Toasts>,
  );
  return { host, asked, paths };
}

/** The button that moves `count` to `there`. */
function moving(count: number, there = MAKE_UP): string {
  const day = shownDay(there.opens_at, "en");
  return WORDS.moveCount(count, `${there.title}, ${day}`);
}

/** Chooses the make-up examination, and why. */
async function chooseMakeUp(host: HTMLElement): Promise<void> {
  await expect.poll(() => host.querySelectorAll("option")).toHaveLength(3);
  choose(host, WORDS.to, MAKE_UP.id);
  await userEvent.fill(host.querySelector("textarea") ?? host, REASON);
}

const headingOf = (host: HTMLElement) => host.querySelector("h1")?.textContent;

/**
 * platform/staff-interface/examinations#Power cut in one room
 * platform/staff-interface/invigilation#Move of several, one without a connection
 */
test("those paused in a room are chosen, and moved to the make-up examination at once", async () => {
  const { attempt: open, ...dewi } = observed("Dewi", "in_progress", 1800);
  const since = "2027-01-11T08:12:00Z";
  const { host, asked, paths } = showMoves({
    cutOff: [
      { ...dewi, ...(open && { attempt: { ...open, last_heard_at: since } }) },
    ],
  });
  await expect
    .poll(() => headingOf(host))
    .toBe(WORDS.headingOfSeveral("Lab 2"));
  expect(paths().filter((path) => path.includes("standing="))).toHaveLength(6);
  expect(paths().filter((path) => path.includes("room=Lab+2"))).toHaveLength(6);
  const boxes = [...host.querySelectorAll<HTMLInputElement>("[type=checkbox]")];
  expect(boxes.map(({ checked }) => checked)).toEqual([
    true,
    true,
    false,
    false,
  ]);
  const { hasLeft, writes } = EXAMINATIONS.invigilation;
  expect(host.textContent).toContain(
    `No connection since ${shownClock(since, "en")}. ${hasLeft("0:30:00")}`,
  );
  expect(host.textContent).toContain(`Paused. ${hasLeft("0:40:00")}`);
  expect(host.textContent).toContain(`Paused. ${hasLeft("0:52:10")}`);
  expect(host.textContent).toContain(`${writes}. ${hasLeft("0:31:00")}`);
  expect(host.textContent).toContain(WORDS.purposeOfSeveral);
  const lost = EXAMINATIONS.invigilation.unsaved.of(1, shownClock(since, "en"));
  expect(host.textContent).not.toContain(lost);
  boxes[2]?.click();
  await expect.poll(() => host.textContent).toContain(lost);
  boxes[2]?.click();
  await expect.poll(() => host.textContent).not.toContain(lost);

  press(buttonOf(host, WORDS.moveCount(2, undefined)));
  await expect
    .poll(() => host.textContent)
    .toContain(WORDS.rules["/examination"]);
  expect(asked).toEqual([]);

  await chooseMakeUp(host);
  press(await shownButton(host, moving(2)));
  await expect
    .poll(() => headingOf(host))
    .toBe(WORDS.movedCount(2, MAKE_UP.title));
  expect(asked.map(({ path, body }) => [path, body])).toEqual(
    [ANI, BUDI].map(({ id, attempt }) => [
      `/v1/examinations/exm_1/entries/${id}/move`,
      {
        examination: MAKE_UP.id,
        reason: REASON,
        attempt: attempt?.id,
        attempt_open: true,
      },
    ]),
  );
  expect(host.textContent).toContain(WORDS.formerCodes);
  expect(host.querySelectorAll(".staff-slips li")).toHaveLength(2);
});

/**
 * platform/staff-interface/examinations#Time that the other test does not limit
 * platform/staff-interface/examinations#Named again once they are moved
 */
test("what the test there does not take is named first, and nobody goes until the next press", async () => {
  const { host, asked, paths } = showMoves({
    leftOut: [{ field: "/additional_seconds/P1", entries: 2 }],
  });
  await chooseMakeUp(host);
  const { of, time, title } = EXAMINATIONS.leftOut;

  press(await shownButton(host, moving(2)));
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toContain(title(MAKE_UP.title));
  await expect
    .poll(() => host.textContent)
    .toContain(of(time("Mathematics"), 2));
  expect(asked).toEqual([]);

  press(buttonOf(host, moving(2)));
  await expect
    .poll(() => headingOf(host))
    .toBe(WORDS.movedCount(2, MAKE_UP.title));
  expect(asked).toHaveLength(2);
  await expect
    .poll(() => host.querySelector("[role=status]")?.textContent)
    .toBe(`${title(MAKE_UP.title)}${time("Mathematics")}`);
  const { pathname } = new URL(`/v1/examinations/${MAKE_UP.id}/entries`, "x:/");
  expect(paths().filter((path) => path === pathname)).toHaveLength(1);
});

/** platform/staff-interface/examinations#One who ended the test before the move */
test("whoever has ended the test meanwhile is not moved, and is named", async () => {
  const { host } = showMoves({
    move: (name) =>
      name === "Budi"
        ? refused(409, "attempt_changed")
        : { added: absentEntry(name), left_out: [] },
  });
  await chooseMakeUp(host);
  press(await shownButton(host, moving(2)));
  await expect
    .poll(() => headingOf(host))
    .toBe(WORDS.moved("Ani", MAKE_UP.title));
  expect(host.textContent).toContain(`Budi: ${WORDS.hasEnded}`);
});

/** platform/staff-interface/examinations#One of three who is in the make-up examination */
test("one who is not moved for a cause of their own does not keep the others", async () => {
  const { host, asked } = showMoves({
    move: (name) =>
      name === "Ani"
        ? refused(409, "entry_exists")
        : {
            added: absentEntry(name, issued("AAAABBBBCCC2")),
            left_out: [],
          },
  });
  await chooseMakeUp(host);
  press(buttonOf(host, WORDS.chooseAll(3)));
  press(await shownButton(host, moving(3)));
  await expect
    .poll(() => headingOf(host))
    .toBe(WORDS.movedCount(2, MAKE_UP.title));
  expect(asked).toHaveLength(3);
  expect(host.textContent).toContain(`Ani: ${ENGLISH.problems.entry_exists}`);
});

/** platform/staff-interface/examinations#Answer lost half-way */
test("a press after an answer was lost moves the rest, and nobody twice", async () => {
  const { host, asked } = showMoves({
    move: (name, sent) => {
      if (sent === 2) {
        throw new TypeError("Failed to fetch");
      }
      // A code is disclosed once for an idempotency key.
      const code = sent === 3 ? {} : issued("AAAABBBBCCC2");
      return { added: absentEntry(name, code), left_out: [] };
    },
  });
  await chooseMakeUp(host);
  press(buttonOf(host, WORDS.chooseAll(3)));
  press(await shownButton(host, moving(3)));
  const rest = await shownButton(host, moving(2));
  expect(host.textContent).toContain(WORDS.movedOf(1, 3));
  expect(host.querySelector("[role=alert]")).not.toBeNull();
  expect(host.querySelector("textarea")?.value).toBe(REASON);

  press(rest);
  await expect
    .poll(() => headingOf(host))
    .toBe(WORDS.movedCount(3, MAKE_UP.title));
  expect(asked.map(({ path }) => /ent_\w+/.exec(path)?.[0])).toEqual([
    "ent_Ani",
    "ent_Budi",
    "ent_Budi",
    "ent_Citra",
  ]);
  expect(asked[2]?.key).toBe(asked[1]?.key);
  expect(host.querySelectorAll(".staff-slips li")).toHaveLength(2);
  const shown = host.textContent;
  const elsewhere = shown.indexOf(CODES.codeWithOthers("Budi"));
  expect(elsewhere).toBeGreaterThan(-1);
  expect(elsewhere).toBeLessThan(shown.indexOf("AAAA BBBB CCC2"));
});

/** platform/staff-interface/examinations#Rest who go on elsewhere */
test("whoever was moved before the rest went elsewhere is named, with the way to their code", async () => {
  const { host } = showMoves({
    move: (name, sent) => {
      if (sent === 2) {
        throw new TypeError("Failed to fetch");
      }
      return { added: absentEntry(name, issued("AAAABBBBCCC2")), left_out: [] };
    },
  });
  await chooseMakeUp(host);
  press(buttonOf(host, WORDS.chooseAll(3)));
  press(await shownButton(host, moving(3)));
  await shownButton(host, moving(2));
  choose(host, WORDS.to, REPEAT.id);
  press(await shownButton(host, moving(2, REPEAT)));

  await expect
    .poll(() => headingOf(host))
    .toBe(WORDS.movedCount(2, REPEAT.title));
  const [link, ...others] = host.querySelectorAll(".staff-list a");
  expect(link?.textContent).toBe(WORDS.moved("Ani", MAKE_UP.title));
  expect(link?.getAttribute("href")).toBe(
    `/examinations/${MAKE_UP.id}/access-codes`,
  );
  expect(others).toEqual([]);
  expect(host.querySelectorAll(".staff-slips li")).toHaveLength(2);
});

test("the button keeps the focus while they are moved, and does nothing until then", async () => {
  const ani = heldAnswer();
  const { host, asked } = showMoves({
    move: (name) =>
      name === "Ani" ? ani.answer : { added: absentEntry(name), left_out: [] },
  });
  await chooseMakeUp(host);
  const move = await shownButton(host, moving(2));
  move.focus();
  press(move);
  await expect.poll(() => host.textContent).toContain(WORDS.movedOf(0, 2));
  press(move);
  await drawn();
  expect(host.textContent).toContain(WORDS.movedOf(0, 2));
  expect(document.activeElement).toBe(move);

  await ani.give({ added: absentEntry("Ani"), left_out: [] });
  await expect
    .poll(() => headingOf(host))
    .toBe(WORDS.movedCount(2, MAKE_UP.title));
  expect(asked).toHaveLength(2);
});

test("whoever was left out before an answer was lost is named at once, and not counted as moved", async () => {
  const { host } = showMoves({
    move: (name, sent) => {
      if (sent === 2) {
        throw new TypeError("Failed to fetch");
      }
      return name === "Ani"
        ? refused(409, "entry_exists")
        : {
            added: absentEntry(name, issued("AAAABBBBCCC2")),
            left_out: [],
          };
    },
  });
  await chooseMakeUp(host);
  press(buttonOf(host, WORDS.chooseAll(3)));
  press(await shownButton(host, moving(3)));
  const rest = await shownButton(host, moving(2));
  const why = `Ani: ${ENGLISH.problems.entry_exists}`;
  expect(host.textContent).toContain(WORDS.movedOf(0, 3));
  expect(host.textContent).toContain(why);

  press(rest);
  await expect
    .poll(() => headingOf(host))
    .toBe(WORDS.movedCount(2, MAKE_UP.title));
  expect(host.textContent).toContain(why);
});

test("more than ten are counted before they are listed", async () => {
  const paused = Array.from({ length: 10 }, (_, index) =>
    observed(`N${String(index)}`, "suspended", 60),
  );
  const { host } = showMoves({ paused });
  await expect
    .poll(() => host.querySelector("summary")?.textContent)
    .toBe(WORDS.chosenOf(10, 11));
  expect(host.querySelector("details")?.open).toBe(false);
});

/** platform/staff-interface/examinations#One who waits with the test open */
test("whoever waits for admission with the test open is to be admitted first", async () => {
  const { host } = showMoves({
    waiting: [
      { ...observed("Eka", "suspended", 60), state: "waiting" },
      {
        id: "ent_Dewi",
        candidate_record: "cnd_Dewi",
        name: "Dewi",
        room: "Lab 2",
        state: "waiting",
      },
    ],
  });
  await expect.poll(() => host.textContent).toContain(WORDS.toAdmitFirst(1));
  expect(host.querySelectorAll("[type=checkbox]")).toHaveLength(3);
});
