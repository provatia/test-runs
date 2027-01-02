import type { Entry, Me, MovedEntry } from "@provatia/platform-client";
import { beforeEach, expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { MoveEntryScreen } from "../../../../../src/screens/examinations/invigilation/move.tsx";
import { shownClock, shownMoment } from "../../../../../src/time/shown.ts";
import { Toasts } from "../../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  press,
  refused,
  shownButton,
  showScreen,
} from "../../../../support.tsx";
import {
  absentEntry,
  choose,
  COORDINATOR,
  cutOffEntry,
  DRAFT,
  holdClock,
  issued,
  listed,
  roomWith,
} from "../support.ts";

const WORDS = EXAMINATIONS.moves;
const SINCE = "2027-01-11T08:17:00Z";

beforeEach(holdClock);

/** Shows the move of Ani out of the examination `exm_1` to `me`. */
function showMove(me: Me = COORDINATOR): HTMLElement {
  return showScreen(
    <Toasts>
      <MoveEntryScreen id="exm_1" entry="ent_Ani" me={me} />
    </Toasts>,
  ).host;
}

/** platform/staff-interface/examinations#Make-up examination of the same title */
test("the examinations a candidate may be moved to are told apart by when they open", async () => {
  answerRequests((path) =>
    path.includes("/entries/")
      ? absentEntry("Ani")
      : path.includes("state=")
        ? {
            data: path.includes("draft")
              ? [11, 18].map((day) =>
                  listed("Mars", day, {
                    id: `exm_${String(day)}`,
                    state: "draft",
                  }),
                )
              : [],
          }
        : DRAFT,
  );
  const host = showMove();
  const options = () =>
    [...host.querySelectorAll("option")].slice(1).map(({ text }) => text);
  await expect.poll(options).toHaveLength(2);
  expect(options()[0]).toMatch(/^Mars, 11 Jan 2027/);
  expect(options()[1]).toMatch(/^Mars, 18 Jan 2027/);
  expect(options()[1]).toContain(EXAMINATIONS.examinations.isDraft);
});

/**
 * platform/staff-interface/examinations#Make-up examination of somebody else
 * platform/staff-interface/examinations#One's own room of the make-up examination
 */
test("whoever is not assigned to the examination chosen is told so before the reason, and whoever is to a room of it goes on there alone", async () => {
  const makeUp = listed("Make-up", 20);
  const bodies: unknown[] = [];
  answerRequests((path, body) => {
    if (body !== undefined) {
      bodies.push(JSON.parse(body));
      return { added: [], left_out: [] };
    }
    return path.includes("/entries/")
      ? absentEntry("Ani")
      : path.includes("state=")
        ? { data: path.includes("published") ? [makeUp] : [] }
        : path.endsWith(makeUp.id)
          ? {
              ...DRAFT,
              ...makeUp,
              rooms: ["Lab 2", "Lab 3"].map((name) => roomWith(name, 0)),
            }
          : DRAFT;
  });
  const chooseFor = async (
    ...rooms: readonly (string | null)[]
  ): Promise<HTMLElement> => {
    const host = showMove({
      ...COORDINATOR,
      assignments: rooms.map((room) => ({ examination: makeUp.id, room })),
    });
    await expect.poll(() => host.querySelectorAll("option")).toHaveLength(2);
    choose(host, WORDS.to, makeUp.id);
    await drawn();
    await shownButton(host, WORDS.move("Ani"));
    return host;
  };
  const alert = (host: HTMLElement) =>
    host.querySelector("[role=alert]")?.textContent;

  expect(alert(await chooseFor())).toBe(WORDS.toBeAssigned("Make-up"));
  const ofWhole = await chooseFor(null);
  expect(alert(ofWhole)).toBeUndefined();
  expect(ofWhole.querySelectorAll("select")).toHaveLength(2);

  const ofRoom = await chooseFor("Lab 3");
  expect(alert(ofRoom)).toBeUndefined();
  expect(
    [...(ofRoom.querySelectorAll("select")[1]?.options ?? [])].map(
      ({ text }) => text,
    ),
  ).toEqual(["Lab 3"]);
  expect(bodies).toEqual([]);
  await userEvent.fill(ofRoom.querySelector("textarea") ?? ofRoom, "Ill");
  press(buttonOf(ofRoom, WORDS.move("Ani")));
  await expect.poll(() => bodies[0]).toMatchObject({ room: "Lab 3" });
});

/** platform/staff-interface/examinations#Taken ill in a tryout of UTBK */
test("the move says that standardised scores there do not compare with those here", async () => {
  const said = async (method: "irt_2pl" | "standardised") => {
    answerRequests((path) =>
      path.includes("/entries/")
        ? absentEntry("Ani")
        : path.includes("state=")
          ? { data: [] }
          : {
              ...DRAFT,
              cohort_scores: [
                {
                  target: "PU_STD",
                  method,
                  mean: 500,
                  standard_deviation: 100,
                },
              ],
            },
    );
    const host = showMove();
    await expect.poll(() => host.textContent).toContain(WORDS.noneToMoveTo);
    return host.textContent;
  };
  const words = EXAMINATIONS.examinations.comparedElsewhere;
  expect(await said("standardised")).toContain(words);
  expect(await said("irt_2pl")).not.toContain(words);
});

/**
 * platform/staff-interface/examinations#Code of a moved candidate
 * platform/staff-interface/examinations#Room that nobody is in yet
 */
test("a candidate is moved to the room chosen, and their new code is shown to be handed over", async () => {
  const at = (hour: number) => new Date(2027, 0, 20, hour).toISOString();
  const makeUp = listed("Make-up", 20, { closes_at: at(17) });
  const bodies: unknown[] = [];
  answerRequests((path, body) => {
    if (body?.includes("preview") === true) {
      return { added: [], left_out: [] };
    }
    if (body !== undefined) {
      bodies.push(JSON.parse(body));
      return {
        withdrawn: absentEntry("Ani", { state: "withdrawn" }),
        added: {
          ...absentEntry("Ani", { id: "ent_new", room: "Lab 3" }),
          entry_number: 7,
          ...issued("AAAABBBBCCCC"),
        },
        left_out: [],
      };
    }
    return path.includes("/entries/")
      ? absentEntry("Ani")
      : path.includes("state=")
        ? { data: path.includes("published") ? [makeUp] : [] }
        : path.endsWith(makeUp.id)
          ? {
              ...DRAFT,
              ...makeUp,
              rooms: [
                roomWith("Lab 2", 1),
                roomWith("Lab 3", 0, { opens_at: at(13), closes_at: at(14) }),
              ],
            }
          : DRAFT;
  });
  const host = showMove();
  await expect.poll(() => host.querySelectorAll("option")).toHaveLength(2);
  choose(host, WORDS.to, makeUp.id);
  await expect.poll(() => host.querySelectorAll("select")).toHaveLength(2);
  expect(
    [...(host.querySelectorAll("select")[1]?.options ?? [])].map(
      ({ text }) => text,
    ),
  ).toEqual([WORDS.chooseRoom, "Lab 2: 08:00 – 17:00", "Lab 3: 13:00 – 14:00"]);
  press(buttonOf(host, WORDS.move("Ani")));
  await expect.poll(() => host.textContent).toContain(WORDS.rules["/room"]);
  expect(bodies).toEqual([]);

  choose(host, WORDS.room, "Lab 3");
  press(buttonOf(host, WORDS.move("Ani")));

  await expect
    .poll(() => host.querySelector("h1")?.textContent)
    .toBe(WORDS.moved("Ani", "Make-up"));
  expect(bodies).toMatchObject([
    {
      examination: makeUp.id,
      room: "Lab 3",
      attempt: null,
      attempt_open: false,
    },
  ]);
  expect(host.textContent).toContain(`${shownMoment(at(13), "en")}, Lab 3`);
  expect(host.querySelector(".staff-new-code")?.textContent).toBe(
    "AAAA BBBB CCCC",
  );
  expect(host.textContent).toContain(WORDS.formerCode);
  expect(host.querySelectorAll(".staff-slips li")).toHaveLength(1);
});

/**
 * Shows the move of Ani, who stands as the last of `standings` that was read
 * says, to the examination "Make-up", which leaves `leftOut` behind, with the
 * bodies of the requests that move her.
 */
async function showMoveToMakeUp(
  standings: readonly Partial<Entry>[],
  leftOut: MovedEntry["left_out"] = [],
): Promise<{ readonly host: HTMLElement; readonly bodies: readonly object[] }> {
  const makeUp = listed("Make-up", 20);
  const bodies: object[] = [];
  let reads = 0;
  answerRequests((path, body) => {
    if (body?.includes("preview") === true) {
      return { added: [], left_out: [] };
    }
    if (body !== undefined) {
      bodies.push(JSON.parse(body) as object);
      return bodies.length < standings.length
        ? refused(409, "attempt_changed")
        : {
            withdrawn: absentEntry("Ani", { state: "withdrawn" }),
            added: absentEntry("Ani", { id: "ent_new" }),
            left_out: leftOut,
          };
    }
    if (path.startsWith("/v1/tests/")) {
      return { timed_units: [{ identifier: "P1", title: "Mathematics" }] };
    }
    if (path.endsWith("/observation")) {
      return cutOffEntry("Ani", SINCE);
    }
    if (path.includes("/entries/")) {
      reads += 1;
      return absentEntry("Ani", standings[reads - 1]);
    }
    return path.includes("state=")
      ? { data: path.includes("published") ? [makeUp] : [] }
      : path.endsWith(makeUp.id)
        ? { ...DRAFT, ...makeUp }
        : DRAFT;
  });
  const host = showMove();
  await expect.poll(() => host.querySelectorAll("option")).toHaveLength(2);
  choose(host, WORDS.to, makeUp.id);
  await userEvent.fill(host.querySelector("textarea") ?? host, "Taken ill");
  return { host, bodies };
}

/**
 * platform/staff-interface/examinations#One who ended the test before the press
 * platform/staff-interface/examinations#One whose test is open
 * platform/staff-interface/invigilation#End and move of one without a connection
 */
test("a candidate who has ended the test since the page was read is moved only at a press after it says so", async () => {
  const attempt = "att_1";
  const { host, bodies } = await showMoveToMakeUp([
    { state: "admitted", attempt, attempt_count: 1, attempt_open: true },
    { state: "completed", attempt, attempt_count: 1, attempt_open: false },
  ]);
  expect(host.textContent).toContain(WORDS.standing.open);
  const lost = EXAMINATIONS.invigilation.unsaved.ofOne(shownClock(SINCE, "en"));
  await expect.poll(() => host.textContent).toContain(lost);
  expect(host.textContent).not.toContain(WORDS.takeBack);

  press(await shownButton(host, WORDS.move("Ani")));
  await expect.poll(() => host.textContent).toContain(WORDS.standing.ended);
  expect(host.querySelector("[role=alert]")?.textContent).toContain(
    WORDS.rules.attempt_changed,
  );
  expect(host.textContent).not.toContain(WORDS.standing.open);
  expect(host.textContent).not.toContain(lost);
  expect(host.textContent).toContain(WORDS.takeBack);
  expect(host.querySelector("textarea")?.value).toBe("Taken ill");

  press(buttonOf(host, WORDS.move("Ani")));
  await expect
    .poll(() => host.querySelector("h1")?.textContent)
    .toBe(WORDS.moved("Ani", "Make-up"));
  expect(bodies).toMatchObject([
    { attempt, attempt_open: true },
    { attempt, attempt_open: false },
  ]);
});

/** platform/staff-interface/examinations#Named again once they are moved */
test("what a candidate has left behind is named once they are moved", async () => {
  const { host } = await showMoveToMakeUp(
    [{}],
    [{ field: "/additional_seconds/P1", entries: 1 }],
  );
  expect(host.textContent).toContain(WORDS.standing.notBegun);

  press(await shownButton(host, WORDS.move("Ani")));
  await expect
    .poll(() => host.querySelector("h1")?.textContent)
    .toBe(WORDS.moved("Ani", "Make-up"));
  const { time, title } = EXAMINATIONS.leftOut;
  await expect.poll(() => host.textContent).toContain(time("Mathematics"));
  expect(host.textContent).toContain(title("Make-up"));
});

test("a move says that there is no other examination once every one is read", async () => {
  const held = Promise.withResolvers<Response>();
  const fetching = vi.spyOn(window, "fetch").mockImplementation((input) => {
    const url = input instanceof Request ? input.url : String(input);
    return url.includes("state=published")
      ? held.promise
      : Promise.resolve(
          Response.json(
            url.includes("state=draft")
              ? { data: [] }
              : url.includes("/entries/")
                ? absentEntry("Ani")
                : DRAFT,
          ),
        );
  });
  onTestFinished(() => fetching.mockRestore());
  const host = showMove();
  await expect.poll(() => host.querySelector("form") === null).toBe(false);
  await drawn();
  expect(host.textContent).not.toContain(WORDS.noneToMoveTo);
  held.resolve(Response.json({ data: [] }));
  await expect.poll(() => host.textContent).toContain(WORDS.noneToMoveTo);
});
