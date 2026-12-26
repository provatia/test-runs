/** The creation of an examination, by the sentence that makes it. */
import { expect, onTestFinished, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";

import type { DeviceCheck, Test } from "@provatia/platform-client";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { NewExamination } from "../../../../src/screens/examinations/new.tsx";
import { Toasts } from "../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  heldAnswer,
  press,
  settle,
  shownButton,
  showScreen,
} from "../../../support.tsx";
import { DRAFT } from "./support.ts";

const WORDS = EXAMINATIONS.examinations;

/** The test `id` titled `title`, which the device check `fitting` fits. */
function titled(
  id: string,
  title: string,
  fitting: DeviceCheck = "none",
): Test {
  return {
    id,
    title,
    version: 1,
    parts: [],
    outcomes: [],
    timed_units: [],
    candidate_needs: { parts: [], scores: [] },
    device_check: fitting,
    shows_solutions: false,
  };
}

/** platform/staff-interface/examinations#Examination of this morning */
test("the creation says until when candidates can start, and that nobody could once that has passed", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  vi.setSystemTime(new Date(2027, 0, 11, 14));
  answerRequests(() => ({ data: [] }));
  const { host } = showScreen(
    <NewExamination
      onMeChanged={() => undefined}
      scopes={["examinations:write"]}
    />,
  );
  const chooseDay = async (daysAhead: number) => {
    const day = host.querySelectorAll<HTMLElement>(".provatia-blank")[2];
    press(day ?? host);
    await drawn();
    const days = host.querySelectorAll<HTMLElement>(
      ":popover-open .staff-options button",
    );
    press(days[daysAhead] ?? host);
    await drawn();
  };

  await chooseDay(0);
  expect(host.textContent).toContain(WORDS.hoursPassed);
  expect(host.textContent).not.toContain("can start until");
  await chooseDay(1);
  expect(host.textContent).toContain(WORDS.consequence("tomorrow, 11:00"));
  expect(host.textContent).not.toContain(WORDS.hoursPassed);
});

test("the week offered for an examination has each day once, though a clock is set back in it", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  const zone = vi
    .spyOn(Intl.DateTimeFormat.prototype, "resolvedOptions")
    .mockReturnValue({
      timeZone: "Europe/London",
    } as Intl.ResolvedDateTimeFormatOptions);
  onTestFinished(() => {
    zone.mockRestore();
    vi.useRealTimers();
  });
  // Half past midnight in London, on the day whose clock is set back at two.
  vi.setSystemTime("2026-10-24T23:30:00Z");
  answerRequests(() => ({ data: [] }));
  const { host } = showScreen(
    <NewExamination
      onMeChanged={() => undefined}
      scopes={["examinations:write"]}
    />,
  );
  // It opens on Monday, the first working day to come.
  press(await shownButton(host, "tomorrow"));
  await drawn();
  expect(
    [...host.querySelectorAll(":popover-open .staff-options li")].map(
      ({ textContent }) => textContent,
    ),
  ).toEqual([
    "Today",
    "Tomorrow",
    "Tue 27 Oct",
    "Wed 28 Oct",
    "Thu 29 Oct",
    "Fri 30 Oct",
    "Sat 31 Oct",
  ]);
});

test("a press meant for a test found before chooses none of those that have just come in its place", async () => {
  settle(0);
  const found = heldAnswer();
  answerRequests((path) =>
    path.startsWith("/v1/tests?")
      ? found.answer
      : { data: path === "/v1/tests" ? [titled("tst_tka", "TKA")] : [] },
  );
  const { host } = showScreen(
    <NewExamination
      onMeChanged={() => undefined}
      scopes={["examinations:write"]}
    />,
  );
  const blank = await shownButton(host, WORDS.whichTest);
  press(blank);
  const option = await shownButton(host, "TKA");
  await userEvent.fill(host.querySelector("[type=search]") ?? host, "TKA");
  await expect.poll(() => option.closest("ul")?.ariaBusy).toBe("true");
  await found.give({
    data: [titled("tst_sd", "TKA SD/MI"), titled("tst_tka", "TKA")],
  });
  await expect.poll(() => option.textContent).toBe("TKA SD/MI");

  press(option);
  await drawn();
  expect(blank.textContent).toBe(WORDS.whichTest);
  settle();
  press(option);
  await expect.poll(() => blank.textContent).toBe("TKA SD/MI");
});

/** platform/staff-interface/results#Test that does not allow its solutions */
test("the creation says that the test chosen shows no solutions, once candidates are to see them", async () => {
  answerRequests((path) => ({
    data: path.startsWith("/v1/tests") ? [titled("tst_tka", "TKA")] : [],
  }));
  const { host } = showScreen(
    <NewExamination
      onMeChanged={() => undefined}
      scopes={["examinations:write"]}
    />,
  );
  press(await shownButton(host, WORDS.whichTest));
  press(await shownButton(host, "TKA"));
  press(await shownButton(host, WORDS.reads.score));
  const solutions = WORDS.reads.score_responses_and_solutions;
  const choice = await shownButton(host, solutions);
  expect(host.textContent).not.toContain(WORDS.noSolutions);

  press(choice);
  await expect
    .poll(() => host.textContent)
    .toContain(`${WORDS.noSolutions} ${WORDS.toShowSolutions}`);
});

/** platform/staff-interface/examinations#Make-up examination created for the absent */
test("an examination created for the absent of another leads back to them", async () => {
  const closed = { ...DRAFT, state: "closed", entries_absent: 3 };
  const created = { ...DRAFT, id: "exm_2" };
  const sent: string[] = [];
  answerRequests((path, body) => {
    if (body !== undefined) {
      sent.push(path);
      return created;
    }
    return path.startsWith("/v1/tests/")
      ? titled(DRAFT.test, "Mars")
      : path === `/v1/examinations/${DRAFT.id}`
        ? closed
        : { data: [] };
  });
  const before = window.location.href;
  onTestFinished(() => {
    history.replaceState(null, "", before);
  });
  history.replaceState(null, "", `/examinations/new?absent=${DRAFT.id}`);
  const { host } = showScreen(
    <NewExamination
      onMeChanged={() => undefined}
      scopes={["examinations:read", "examinations:write"]}
    />,
  );

  await shownButton(host, WORDS.laterChosen);
  press(buttonOf(host, WORDS.submitCreate));

  await expect
    .poll(() => window.location.pathname)
    .toBe(`/examinations/${DRAFT.id}/absent`);
  expect(sent).toEqual(["/v1/examinations"]);
});

/** A coordinator, as they read themselves once they have created `exm_2`. */
const CREATOR = {
  roles: ["coordinator"],
  assignments: [{ examination: "exm_2", room: null }],
};

/**
 * The creation of an examination of the test `title`, open, in an organisation
 * with `groups`. It is created as `exm_2`, to which each group but those
 * `lost` is added, by `CREATOR`, of whom `given` holds each reading that the
 * screen passes on.
 */
async function forGroups(
  title: string,
  lost: readonly string[] = [],
  groups: readonly string[] = ["Class A", "Class B", "Class C"],
) {
  const sent: [path: string, body: unknown][] = [];
  const given: unknown[] = [];
  answerRequests((path, body) => {
    if (body !== undefined) {
      const given = JSON.parse(body) as { readonly group?: string };
      sent.push([path, given]);
      return given.group === undefined
        ? { ...DRAFT, id: "exm_2" }
        : lost.includes(given.group)
          ? Promise.reject(new TypeError("Failed to fetch"))
          : { data: [] };
    }
    return path === "/v1/me"
      ? CREATOR
      : path.startsWith("/v1/tests/")
        ? titled(DRAFT.test, title)
        : {
            data: path.startsWith("/v1/groups")
              ? groups.map((name) => ({ id: name, name }))
              : [],
          };
  });
  const before = window.location.href;
  onTestFinished(() => {
    history.replaceState(null, "", before);
  });
  history.replaceState(null, "", `/examinations/new?test=${DRAFT.test}`);
  const { host } = showScreen(
    <Toasts>
      <NewExamination
        scopes={["examinations:write"]}
        onMeChanged={(me) => given.push(me)}
      />
    </Toasts>,
  );
  press(await shownButton(host, WORDS.whom));
  /** Ticks each of `groups`, or takes the tick from one that has it. */
  const tick = async (...groups: readonly string[]) => {
    for (const name of groups) {
      await userEvent.click(page.getByRole("checkbox", { name }));
    }
  };
  const create = async () => {
    press(buttonOf(host, WORDS.submitCreate));
    await expect
      .poll(() => window.location.pathname)
      .toBe("/examinations/exm_2");
  };
  return { host, sent, given, tick, create };
}

/** The entry of a group in the examination that was created. */
const entryOf = (group: string) => [
  "/v1/examinations/exm_2/entries",
  { group },
];

/** platform/staff-interface/navigation#Examination of one's own with its first room */
test("whoever creates an examination is read again, with their assignment to it", async () => {
  const { tick, create, given } = await forGroups("Mars");
  await tick("Class A");
  await create();

  expect(given).toEqual([CREATOR]);
});

/** platform/staff-interface/accessibility#Day that does not exist in a sentence */
test.each([
  ["day", 2, ["31", "11", "2027"], ENGLISH.time.rules.date, "offered"],
  ["time", 3, ["25", "00"], ENGLISH.time.rules.time, "offered"],
  ["last day", 4, ["31", "11", "2027"], WORDS.lastDayRule, "offered"],
  ["last day", 4, ["31", "11", "2027"], WORDS.lastDayRule, "minutes"],
] as const)(
  "an examination whose %s does not exist is not created, until another is chosen in its place",
  async (_, place, entered, rule, chosen) => {
    const { host, sent, tick, create } = await forGroups("Mars");
    await tick("Class A");
    const blank = host.querySelectorAll(".provatia-blank")[place] ?? host;
    const open = () => host.querySelector(":popover-open");
    const parts = () =>
      [...(open()?.querySelectorAll("fieldset input") ?? [])].map(
        (part) => (part as HTMLInputElement).value,
      );
    await userEvent.click(blank);
    const usual = parts();
    for (const [index, text] of entered.entries()) {
      await userEvent.fill(page.getByRole("textbox").nth(index), text);
    }
    await userEvent.click(page.getByRole("heading", { level: 1 }));
    expect(open()).toBeNull();

    await userEvent.click(buttonOf(host, WORDS.submitCreate));
    expect(parts()).toEqual(entered);
    expect(open()?.textContent).toContain(rule);
    expect(document.activeElement).toBe(
      open()?.querySelector("fieldset input"),
    );
    expect(sent).toEqual([]);

    if (chosen === "minutes") {
      await userEvent.fill(page.getByRole("spinbutton"), "90");
    } else {
      // The one that counted all along.
      await userEvent.click(open()?.querySelector("[aria-current]") ?? host);
      await userEvent.click(blank);
    }
    expect(parts()).toEqual(usual);
    await create();
    expect(sent[0]?.[0]).toBe("/v1/examinations");
  },
);

/** platform/staff-interface/examinations#Try-out for two classes */
test("an examination is created for two groups, which its title names, and each is entered", async () => {
  const { host, sent, tick, create } = await forGroups("Mars");
  // The third is taken back before it is created.
  await tick("Class C", "Class B", "Class A", "Class C");
  expect(host.textContent).toContain("Class A and Class B");
  await create();
  const [created, ...entered] = sent;
  expect(created).toEqual([
    "/v1/examinations",
    expect.objectContaining({ title: "Mars, Class A, Class B" }),
  ]);
  expect(entered).toEqual([entryOf("Class A"), entryOf("Class B")]);
});

/** platform/staff-interface/accessibility#Ten classes */
test("groups are offered, named, and entered by their names, a number in one by its value", async () => {
  const { host, sent, tick, create } = await forGroups(
    "Mars",
    [],
    ["X-1", "X-10", "X-2", "X-3"],
  );
  await expect
    .poll(() =>
      [...host.querySelectorAll(":popover-open [type=checkbox]")].map(
        (box) => (box as HTMLInputElement).labels?.[0]?.textContent,
      ),
    )
    .toEqual(["X-1", "X-2", "X-3", "X-10"]);
  await tick("X-10", "X-2");
  expect(host.textContent).toContain("X-2 and X-10");
  await create();
  expect(sent.slice(1)).toEqual([entryOf("X-2"), entryOf("X-10")]);
});

/** platform/staff-interface/examinations#Second of three groups not entered */
test("a group that is not entered is named, and the others are entered", async () => {
  const { host, sent, tick, create } = await forGroups("Mars", ["Class B"]);
  await tick("Class A", "Class B", "Class C");
  await create();
  expect(sent.slice(1)).toEqual(["Class A", "Class B", "Class C"].map(entryOf));
  await expect
    .poll(() => host.textContent)
    .toContain(WORDS.notEntered("Class B"));
});

/** platform/staff-interface/examinations#Try-out for two classes */
test.for([
  [182, true],
  [183, false],
] as const)(
  "the names of two groups stand in the title of a test of %d characters: %s",
  async ([length, areNamed]) => {
    const title = "M".repeat(length);
    const { sent, tick, create } = await forGroups(title);
    await tick("Class A", "Class B");
    await create();
    expect(sent[0]?.[1]).toMatchObject({
      title: areNamed ? `${title}, Class A, Class B` : title,
    });
  },
);

test("an examination asks who takes it once every group is taken back", async () => {
  const { host, sent, tick } = await forGroups("Mars");
  await tick("Class A", "Class A");
  press(buttonOf(host, WORDS.submitCreate));
  await expect.poll(() => host.textContent).toContain(WORDS.whomRule);
  expect(sent).toEqual([]);
});

/**
 * The device check an examination is created with, once each of `steps` has
 * chosen a test by its title or set a check: of the listening tests "Heard"
 * and "Heard too", "Spoken", and "Read". The address holds `query`.
 */
async function checkAfter(
  steps: readonly (string | { readonly check: DeviceCheck })[],
  query = "",
): Promise<unknown> {
  const tests = [
    titled("tst_heard", "Heard", "sound"),
    titled("tst_heard_too", "Heard too", "sound"),
    titled("tst_spoken", "Spoken", "sound_and_microphone"),
    titled("tst_read", "Read"),
  ];
  const sent: { readonly device_check?: unknown }[] = [];
  answerRequests((path, body) => {
    if (body !== undefined) {
      sent.push(JSON.parse(body) as { readonly device_check?: unknown });
      return { ...DRAFT, id: "exm_2" };
    }
    return path === `/v1/examinations/${DRAFT.id}`
      ? { ...DRAFT, test: "tst_heard", device_check: "none" }
      : (tests.find(({ id }) => path === `/v1/tests/${id}`) ?? {
          data: path.startsWith("/v1/tests") ? tests : [],
        });
  });
  const before = window.location.href;
  onTestFinished(() => {
    history.replaceState(null, "", before);
  });
  history.replaceState(null, "", `/examinations/new${query}`);
  const { host } = showScreen(
    <NewExamination
      onMeChanged={() => undefined}
      scopes={["examinations:read", "examinations:write"]}
    />,
  );
  await shownButton(host, WORDS.whom);
  /** Opens the blank `number`, and presses what its choice calls `name`. */
  const choose = async (number: number, name: string) => {
    press(
      host.querySelectorAll<HTMLElement>(".provatia-blank")[number] ?? host,
    );
    const offered = () =>
      [...host.querySelectorAll<HTMLElement>(":popover-open button")].find(
        ({ textContent }) => textContent === name,
      );
    await expect.poll(offered).toBeDefined();
    press(offered() ?? host);
    await drawn();
  };
  for (const step of steps) {
    if (typeof step === "string") {
      await choose(0, step);
    } else {
      press(host.querySelector<HTMLElement>("summary") ?? host);
      const checks = page.getByRole("radiogroup", { name: WORDS.deviceCheck });
      const name = WORDS.deviceChecks[step.check];
      await userEvent.click(checks.getByRole("radio", { name }));
    }
  }
  await choose(1, WORDS.later);
  press(buttonOf(host, WORDS.submitCreate));
  await expect.poll(() => window.location.pathname).toBe("/examinations/exm_2");
  expect(sent).toHaveLength(1);
  return sent[0]?.device_check;
}

/** platform/staff-interface/examinations#Listening test chosen */
test.for([
  [["Heard"], "", "sound"],
  [["Heard", "Spoken"], "", "sound_and_microphone"],
  [["Spoken", "Read"], "", "none"],
  [[], "?test=tst_heard", "sound"],
] as const)(
  "after %o, an examination of the address %o starts with the device check %o",
  async ([steps, query, check]) => {
    expect(await checkAfter(steps, query)).toBe(check);
  },
);

/** platform/staff-interface/examinations#Check turned off */
test.for([
  [["Heard too"], "none"],
  [["Read", "Heard too"], "none"],
] as const)(
  "a device check that a person set stays with the further tests %o",
  async ([further, check]) => {
    expect(await checkAfter(["Heard", { check }, ...further])).toBe(check);
  },
);

/** platform/staff-interface/examinations#Like an examination without a check */
test.for([[[]], [["Heard too"]], [["Read", "Heard too"]]] as const)(
  "an examination made like another keeps the device check of that one after %o",
  async ([steps]) => {
    expect(await checkAfter(steps, `?like=${DRAFT.id}`)).toBe("none");
  },
);
