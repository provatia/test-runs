/** The creation of an examination, by the sentence that makes it. */
import "@provatia/tokens/tokens.css";
import { expect, onTestFinished, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";

import type { DeviceCheck, Test } from "@provatia/platform-client";

import "../../../../src/components/components.css";
import { MeContext } from "../../../../src/api/staff-session.ts";
import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import "../../../../src/screens/examinations/examinations.css";
import { NewExamination } from "../../../../src/screens/examinations/new.tsx";
import { shownTime } from "../../../../src/time/shown.ts";
import { Toasts } from "../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  enlargeText,
  heldAnswer,
  press,
  settle,
  shownButton,
  showScreen,
} from "../../../support.tsx";
import { COORDINATOR, DRAFT, titledTest } from "./support.ts";

const WORDS = EXAMINATIONS.examinations;

/** The blank `number` of the sentence in `host`, counted from 0. */
function blankOf(host: HTMLElement, number: number): HTMLElement {
  return host.querySelectorAll<HTMLElement>(".provatia-blank")[number] ?? host;
}

/**
 * The creation of an examination, of the test `offered` if given, at 14:05 on
 * 11 January 2027, a Monday, which proposes the next day at 08:00 for 3 hours;
 * the clock stands still. What it sends is in `sent`.
 */
function atFivePastTwo(offered?: Test) {
  vi.useFakeTimers({ toFake: ["Date"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  vi.setSystemTime(new Date(2027, 0, 11, 14, 5));
  const sent: unknown[] = [];
  answerRequests((path, body) => {
    if (body !== undefined) {
      sent.push(JSON.parse(body));
      return DRAFT;
    }
    return path.startsWith("/v1/tests/") ? offered : { data: [] };
  });
  const before = window.location.href;
  onTestFinished(() => {
    history.replaceState(null, "", before);
  });
  history.replaceState(
    null,
    "",
    `/examinations/new${offered === undefined ? "" : `?test=${offered.id}`}`,
  );
  const { host } = showScreen(
    <NewExamination
      onMeChanged={() => undefined}
      scopes={["examinations:write"]}
    />,
  );
  /** Opens the choice of a blank from the day on, and gives what it offers. */
  const open = async (blank: 2 | 3 | 4): Promise<readonly HTMLElement[]> => {
    press(blankOf(host, blank));
    await drawn();
    return [
      ...host.querySelectorAll<HTMLElement>(
        ":popover-open .staff-options button",
      ),
    ];
  };
  const choose = async (blank: 2 | 3 | 4, name: string) => {
    const offered = await open(blank);
    press(offered.find(({ textContent }) => textContent === name) ?? host);
    await drawn();
  };
  return { host, sent, open, choose, time: () => blankOf(host, 3).textContent };
}

/** platform/staff-interface/examinations#Examination at once */
test("an examination of today opens at once where its hour has passed, and is offered now and the hours to come", async () => {
  const { host, open, choose, time } = atFivePastTwo();
  await choose(2, "Today");
  expect(time()).toBe("14:05");
  expect(host.textContent).toContain(WORDS.startsUntil("17:05"));

  const offered = await open(3);
  expect(offered.map(({ textContent }) => textContent)).toEqual([
    WORDS.now,
    "15:00",
    "16:00",
  ]);
  press(offered[1] ?? host);
  await choose(2, "Tomorrow");
  await choose(2, "Today");
  expect(time()).toBe("15:00");
  vi.setSystemTime(new Date(2027, 0, 11, 14, 9));
  await choose(3, WORDS.now);
  expect(time()).toBe("14:09");
});

/** platform/staff-interface/examinations#Examination of this morning */
test("the creation says until when candidates can start, and that nobody could once that has passed", async () => {
  const { host, open, choose } = atFivePastTwo();
  const enter = async (blank: 2 | 3, ...parts: readonly string[]) => {
    await open(blank);
    const fields = host.querySelectorAll(":popover-open fieldset input");
    for (const [index, part] of parts.entries()) {
      await userEvent.fill(fields[index] ?? host, part);
    }
    await userEvent.keyboard("{Enter}");
    await drawn();
  };
  await choose(2, "Today");
  await enter(3, "8", "0");
  expect(host.textContent).toContain(WORDS.hoursPassed);
  expect(host.textContent).not.toContain("can start until");
  await choose(2, "Tomorrow");
  expect(host.textContent).toContain(WORDS.startsUntil("tomorrow, 11:00"));
  expect(host.textContent).not.toContain(WORDS.hoursPassed);
  await enter(2, "10", "1", "2027");
  expect(host.textContent).toContain(WORDS.hoursPassed);
});

/** platform/staff-interface/examinations#Homework without a time limit */
test("the creation says that nothing ends a test without a time limit, and offers that everyone stops at the last start, wherever that moves", async () => {
  const { host, sent, choose } = atFivePastTwo(titledTest("tst_1", "Mars"));
  await shownButton(host, WORDS.whom);
  const said = () =>
    [...host.querySelectorAll("[role=status]")]
      .map(({ textContent }) => textContent)
      .find((text) => text.startsWith(WORDS.startsUntil("tomorrow, 11:00")));
  expect(said()).toContain(WORDS.endless);

  const stops = page.getByRole("checkbox", {
    name: WORDS.stopEveryone("tomorrow at 11:00"),
  });
  await userEvent.click(stops);
  expect(said()).toContain(WORDS.everyoneStops("tomorrow at 11:00"));
  expect(said()).not.toContain(WORDS.endless);
  expect(document.activeElement).toBe(stops.element());

  await choose(4, "2 hours");
  await expect
    .poll(() => host.textContent)
    .toContain(WORDS.everyoneStops("tomorrow at 10:00"));
  press(blankOf(host, 1));
  press(await shownButton(host, WORDS.later));
  await drawn();
  press(buttonOf(host, WORDS.submitCreate));
  const ends = new Date(2027, 0, 12, 10).toISOString();
  await expect
    .poll(() => sent)
    .toEqual([expect.objectContaining({ closes_at: ends, ends_at: ends })]);
});

/** platform/staff-interface/examinations#Everyone stops at the last start of a timed test */
test("the creation says that everyone stops where that is stated, and that each has their own time where it is not", async () => {
  const timed = titledTest("tst_1", "Mars", { maximum_seconds: 3_600 });
  const { host } = atFivePastTwo(timed);
  await shownButton(host, WORDS.whom);
  expect(host.textContent).toContain(WORDS.goesOn);
  expect(host.textContent).not.toContain(
    WORDS.stopEveryone("tomorrow at 11:00"),
  );

  await userEvent.click(page.getByText(WORDS.moreSettings));
  const end = page.getByRole("group", { name: WORDS.endsAt });
  for (const [index, part] of ["12", "1", "2027", "11", "0"].entries()) {
    await userEvent.fill(end.getByRole("textbox").nth(index), part);
  }
  await expect
    .poll(() => host.textContent)
    .toContain(WORDS.everyoneStops("tomorrow at 11:00"));
  expect(host.textContent).not.toContain(WORDS.goesOn);
});

/** platform/staff-interface/accessibility#Hours offered in a narrow window */
test.for([320, 360, 400, 480, 560, 640, 720, 800])(
  "every usual hour is seen as the choice of the time opens in a window of %i pixels",
  async (width) => {
    await page.viewport(width, 800);
    const { host, open } = atFivePastTwo();
    expect(await open(3)).toHaveLength(9);
    const hours = host.querySelector(":popover-open .staff-options") ?? host;
    expect(hours.scrollHeight).toBe(hours.clientHeight);
  },
);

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
      : { data: path === "/v1/tests" ? [titledTest("tst_tka", "TKA")] : [] },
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
    data: [titledTest("tst_sd", "TKA SD/MI"), titledTest("tst_tka", "TKA")],
  });
  await expect.poll(() => option.textContent).toMatch(/^TKA SD\/MI/);

  press(option);
  await drawn();
  expect(blank.textContent).toBe(WORDS.whichTest);
  settle();
  press(option);
  await expect.poll(() => blank.textContent).toBe("TKA SD/MI");
});

/** platform/staff-interface/examinations#Two teachers' tests of one title */
test("of two tests of one title, the choice says under each who made it and when", async () => {
  answerRequests((path) => ({
    data: path.startsWith("/v1/tests")
      ? [
          titledTest("tst_2", "Geography", { created_by: "Dedi" }),
          titledTest("tst_1", "Geography", { created_by: "Sinta" }),
          titledTest("tst_0", "Geography"),
        ]
      : [],
  }));
  const { host } = showScreen(
    <NewExamination
      onMeChanged={() => undefined}
      scopes={["examinations:write"]}
    />,
  );
  press(await shownButton(host, WORDS.whichTest));
  await shownButton(host, "Geography");
  const time = shownTime("2027-01-02T07:05:00Z", "en");
  expect(
    [...host.querySelectorAll(".staff-options button")].map(
      (button) => button.querySelector("small")?.textContent,
    ),
  ).toEqual([
    `Made by Dedi, ${time}`,
    `Made by Sinta, ${time}`,
    `Made, ${time}`,
  ]);
});

/** platform/staff-interface/results#Test that does not allow its solutions */
test("the creation says that the test chosen shows no solutions, once candidates are to see them", async () => {
  answerRequests((path) => ({
    data: path.startsWith("/v1/tests") ? [titledTest("tst_tka", "TKA")] : [],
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

/** platform/staff-interface/examinations#Test changed since the examination */
test.for([
  ["like", 2],
  ["absent", 2],
  ["like", 1],
] as const)(
  "an examination made by ?%s= of one whose test was changed since is created with version %i",
  async ([way, version]) => {
    const sent: unknown[] = [];
    answerRequests((path, body) => {
      if (body !== undefined) {
        sent.push(JSON.parse(body));
      }
      return path.startsWith("/v1/tests/")
        ? titledTest(DRAFT.test, "Mars", {
            version: path.endsWith("?version=1") ? 1 : 2,
          })
        : path.startsWith("/v1/examinations")
          ? { ...DRAFT, test_version: 1 }
          : { data: [] };
    });
    const before = window.location.href;
    onTestFinished(() => {
      history.replaceState(null, "", before);
    });
    history.replaceState(null, "", `/examinations/new?${way}=${DRAFT.id}`);
    const { host } = showScreen(
      <NewExamination
        onMeChanged={() => undefined}
        scopes={["examinations:read", "examinations:write"]}
      />,
    );
    const former = await shownButton(host, WORDS.useTestVersion(1));
    expect(host.textContent).toContain(WORDS.likeLatest(2));
    if (version === 1) {
      press(former);
      await shownButton(host, WORDS.useTestVersion(2));
      expect(host.textContent).toContain(WORDS.earlierVersion(1, 2));
    }
    if (way === "like") {
      press(blankOf(host, 1));
      press(await shownButton(host, WORDS.later));
      await drawn();
    }

    press(await shownButton(host, WORDS.submitCreate));

    await expect
      .poll(() => window.location.pathname)
      .toBe(`/examinations/${DRAFT.id}${way === "absent" ? "/absent" : ""}`);
    expect(sent).toEqual([
      expect.objectContaining({ test: DRAFT.test, test_version: version }),
    ]);
  },
);

/** platform/staff-interface/examinations#Make-up examination created for the absent */
test("an examination created for the absent of another leads back to them", async () => {
  const closed = { ...DRAFT, state: "closed", entries_not_taken: 3 };
  const created = { ...DRAFT, id: "exm_2" };
  const sent: string[] = [];
  answerRequests((path, body) => {
    if (body !== undefined) {
      sent.push(path);
      return created;
    }
    return path.startsWith("/v1/tests/")
      ? titledTest(DRAFT.test, "Mars")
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
        ? titledTest(DRAFT.test, title)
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
  /**
   * Ticks each of `groups` in the choice, which is open, or takes the tick from
   * one that has it, and closes the choice.
   */
  const tick = async (...groups: readonly string[]) => {
    for (const name of groups) {
      await userEvent.click(page.getByRole("checkbox", { name }));
    }
    await userEvent.keyboard("{Escape}");
    await drawn();
  };
  /** Whom the sentence names. */
  const chosen = () => blankOf(host, 1).textContent;
  const create = async () => {
    press(buttonOf(host, WORDS.submitCreate));
    await expect
      .poll(() => window.location.pathname)
      .toBe("/examinations/exm_2");
  };
  return { host, sent, given, tick, chosen, create };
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
    const blank = blankOf(host, place);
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

/** platform/staff-interface/examinations#Hour and a half entered as 1.5 */
test.for(["1.5", "0", "", "99999999999999"])(
  "an examination open for the minutes '%s' is not created, until others are entered",
  async (entered) => {
    const { host, sent, tick, create } = await forGroups("Mars");
    await tick("Class A");
    const field = page.getByRole("spinbutton", { name: WORDS.anotherLength });
    await userEvent.click(blankOf(host, 4));
    await userEvent.fill(field, entered);
    await userEvent.click(page.getByRole("heading", { level: 1 }));
    await userEvent.click(buttonOf(host, WORDS.submitCreate));

    expect(document.activeElement).toBe(field.element());
    expect(field.element()).toHaveProperty("value", entered);
    await expect
      .element(field)
      .toHaveAccessibleDescription(WORDS.anotherLengthRule(525_600));
    expect(sent).toEqual([]);

    await userEvent.fill(field, "90");
    await expect.element(field).not.toHaveAccessibleDescription();
    await create();
    const [, body] = sent[0] as [string, Record<string, string>];
    expect(
      Date.parse(body["closes_at"] ?? "") - Date.parse(body["opens_at"] ?? ""),
    ).toBe(90 * 60_000);
  },
);

test("a length or a last day that is chosen takes the place of minutes that do not count", async () => {
  const { host, tick } = await forGroups("Mars");
  await tick("Class A");
  const field = page.getByRole("spinbutton", { name: WORDS.anotherLength });
  const blank = blankOf(host, 4);
  await userEvent.click(blank);
  const usual = Number((field.element() as HTMLInputElement).value);
  await userEvent.fill(field, "1.5");
  // The one that counted all along.
  const chosen = host.querySelector(":popover-open [aria-current]");
  await userEvent.click(chosen ?? host);
  await userEvent.click(blank);
  await expect.element(field).toHaveValue(usual);

  await userEvent.fill(field, "1.5");
  const year = page.getByRole("textbox", { name: ENGLISH.time.parts.year });
  await userEvent.fill(
    year,
    String(Number((year.element() as HTMLInputElement).value) + 1),
  );
  await userEvent.click(page.getByRole("heading", { level: 1 }));
  await userEvent.click(blank);
  await expect.element(field).not.toHaveAccessibleDescription();
  expect(Number((field.element() as HTMLInputElement).value)).toBeGreaterThan(
    usual,
  );
});

/** platform/staff-interface/examinations#Try-out for two classes */
test("an examination is created for two groups, which its title names, and each is entered", async () => {
  const { sent, tick, chosen, create } = await forGroups("Mars");
  // The third is taken back before it is created.
  await tick("Class C", "Class B", "Class A", "Class C");
  expect(chosen()).toBe("Class A and Class B");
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
  const { host, sent, tick, chosen, create } = await forGroups(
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
  expect(chosen()).toBe("X-2 and X-10");
  await create();
  expect(sent.slice(1)).toEqual([entryOf("X-2"), entryOf("X-10")]);
});

/** The groups of the years X to XII, each with the classes 1 to `classes`. */
const years = (classes: number) =>
  ["X", "XI", "XII"].flatMap((year) =>
    Array.from(
      { length: classes },
      (_, index) => `${year}-${String(index + 1)}`,
    ),
  );

/** platform/staff-interface/examinations#Ten classes at once */
test("all groups are chosen by one press, counted in the sentence, and left out of the title", async () => {
  const groups = years(10).slice(0, 10);
  const { host, sent, chosen, create } = await forGroups("Mars", [], groups);
  press(await shownButton(host, WORDS.allGroups(10)));
  await expect.poll(chosen).toBe(WORDS.groupCount(10));
  await create();
  expect(sent[0]?.[1]).toMatchObject({ title: "Mars" });
  expect(sent.slice(1)).toEqual(groups.map(entryOf));
});

/** platform/staff-interface/examinations#Classes of one year */
test("the groups found by a part of their names are chosen together, beside those chosen before", async () => {
  const { host, sent, tick, chosen, create } = await forGroups(
    "Mars",
    [],
    years(4),
  );
  const find = async (name: string) => {
    press(blankOf(host, 1));
    await userEvent.fill(
      page.getByRole("searchbox", { name: WORDS.findGroup }),
      name,
    );
  };
  await tick("X-2");
  await find("xi-");
  press(await shownButton(host, WORDS.allGroups(4)));
  await expect.poll(chosen).toBe("X-2, XI-1, XI-2, XI-3, and XI-4");

  await find("xi-3");
  await tick("XI-3");
  expect(chosen()).toBe("X-2, XI-1, XI-2, and XI-4");
  await find("Mars");
  await expect.poll(() => host.textContent).toContain(WORDS.noSuchGroup);
  await create();
  expect(sent[0]?.[1]).toMatchObject({ title: "Mars, X-2, XI-1, XI-2, XI-4" });
});

test("the choice of whom, opened for the first time, gives the focus to the first group", async () => {
  answerRequests((path) => ({
    data: path === "/v1/groups" ? [{ id: "grp_1", name: "X-1" }] : [],
  }));
  const { host } = showScreen(
    <NewExamination
      onMeChanged={() => undefined}
      scopes={["examinations:write"]}
    />,
  );
  const blank = await shownButton(host, WORDS.whom);
  await drawn();
  blank.focus();
  await userEvent.keyboard("{Enter}");
  await expect
    .poll(() => (document.activeElement as HTMLInputElement).value)
    .toBe("grp_1");
});

/** platform/staff-interface/examinations#Examination before any group */
test("the choice of whom says that a file makes groups, with the way there for whoever may enter one", async () => {
  answerRequests(() => ({ data: [] }));
  for (const scopes of [["candidates:write"], []] as const) {
    const { host } = showScreen(
      <MeContext value={{ ...COORDINATOR, scopes }}>
        <NewExamination
          onMeChanged={() => undefined}
          scopes={["examinations:write"]}
        />
      </MeContext>,
    );
    press(await shownButton(host, WORDS.whom));
    await expect.poll(() => host.textContent).toContain(WORDS.noGroup);
    expect(
      host.querySelector("a[href='/candidates/import']")?.textContent,
    ).toBe(scopes.length === 0 ? undefined : WORDS.enterGroups);
  }
});

/** platform/staff-interface/accessibility#Tests beyond the foot of a list */
test.each(["100%", "200%"])(
  "a list of more tests than it shows ends within a line of one, with text at %s",
  async (size) => {
    enlargeText(size);
    answerRequests((path) => ({
      data: path.startsWith("/v1/tests")
        ? Array.from({ length: 10 }, (_, index) =>
            titledTest(`tst_${String(index)}`, "Mars"),
          )
        : [],
    }));
    const { host } = showScreen(
      <NewExamination
        onMeChanged={() => undefined}
        scopes={["examinations:write", "content:read"]}
      />,
    );
    press(await shownButton(host, WORDS.whichTest));
    await expect
      .poll(() => host.querySelectorAll(".staff-options li").length)
      .toBe(10);
    const list = host.querySelector(".staff-options") ?? host;
    const { bottom } = list.getBoundingClientRect();
    const cut = [...list.querySelectorAll("button span span, small")]
      .flatMap((said) => {
        const words = document.createRange();
        words.selectNodeContents(said);
        return [...words.getClientRects()];
      })
      .find((line) => line.top < bottom && line.bottom > bottom);
    const { top = 0, height = 0 } = cut ?? {};
    expect((bottom - top) / height).toBeGreaterThan(0.25);
    expect((bottom - top) / height).toBeLessThan(0.75);
  },
);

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
    titledTest("tst_heard", "Heard", { device_check: "sound" }),
    titledTest("tst_heard_too", "Heard too", { device_check: "sound" }),
    titledTest("tst_spoken", "Spoken", {
      device_check: "sound_and_microphone",
    }),
    titledTest("tst_read", "Read"),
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
    press(blankOf(host, number));
    const offered = () =>
      [...host.querySelectorAll<HTMLElement>(":popover-open button")].find(
        (button) =>
          (button.querySelector(".staff-option-told > span") ?? button)
            .textContent === name,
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
