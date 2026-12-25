import { pressEnterAt } from "@provatia/browser-testing/keys";
import type { Entry, ExaminationInFull } from "@provatia/platform-client";
import { expect, onTestFinished, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ExaminationCandidates } from "../../../../src/screens/examinations/candidates.tsx";
import { NewExamination } from "../../../../src/screens/examinations/new.tsx";
import { Toasts } from "../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  groupOfOtherRooms,
  press,
  settle,
  shownButton,
  showScreen,
} from "../../../support.tsx";
import { DRAFT } from "./support.ts";

const WORDS = EXAMINATIONS.examinations;

/** The entry of `name` in `state`, admitted to `attempts` attempts. */
function entryOf(name: string, state: Entry["state"], attempts = 0): Entry {
  return {
    id: name,
    candidate_record: name,
    name,
    reference: name,
    state,
    attempt_count: attempts,
    attempt_open: false,
    room: null,
    created_at: "2027-01-11T08:00:00Z",
  };
}

/** What stands in each row of an examination in `state`, with its button. */
async function rowsOf(state: string): Promise<readonly string[]> {
  const entries = [
    entryOf("Ani", "absent"),
    entryOf("Budi", "waiting"),
    entryOf("Citra", "completed", 1),
    entryOf("Dian", "withdrawn"),
    entryOf("Eka", "withdrawn", 1),
    entryOf("Fajar", "admitted"),
    { ...entryOf("Gita", "admitted", 1), attempt_open: true },
  ];
  answerRequests((path) =>
    path.includes("/entries")
      ? { data: entries }
      : path.includes("/groups") || path.includes("/tests")
        ? { data: [] }
        : { id: "exm_1", title: "Mars", state, entries: 3 },
  );
  const { host } = showScreen(
    <ExaminationCandidates
      id="exm_1"
      scopes={["examinations:write", "candidates:read"]}
    />,
  );
  const rows = () => [...host.querySelectorAll("li")];
  await expect.poll(() => rows().length).toBe(entries.length);
  return rows().map((row) => {
    // The one that acts on the entry, beside the one that opens its context.
    const button = row.querySelector("button:not([popovertarget])")?.ariaLabel;
    return `${row.textContent} [${button ?? "no button"}]`;
  });
}

test("a candidate is withdrawn unless they wait or their attempt is open, and reinstated with what they finished until the examination is closed", async () => {
  const published = await rowsOf("published");
  expect(published[0]).toContain(`[${WORDS.withdrawCandidate("Ani")}]`);
  expect(published[1]).toContain("[no button]");
  expect(published[2]).toContain(`[${WORDS.withdrawCandidate("Citra")}]`);
  expect(published[3]).not.toContain(WORDS.finishedIsKept);
  expect(published[3]).toContain(`[${WORDS.reinstateCandidate("Dian")}]`);
  expect(published[4]).toContain(WORDS.finishedIsKept);
  // platform/entries#Entry admitted before its start
  expect(published[5]).toContain(`[${WORDS.withdrawCandidate("Fajar")}]`);
  expect(published[6]).toContain("[no button]");

  for (const row of await rowsOf("closed")) {
    expect(row).toContain("[no button]");
  }
});

/** The candidates of a draft in which `entry` alone is entered. */
function draftOf(answer: (path: string, body?: string) => unknown) {
  answerRequests(
    (path, body) =>
      answer(path, body) ??
      (path.includes("/groups") || path.includes("/tests")
        ? { data: [] }
        : { id: "exm_1", title: "Mars", state: "draft", entries: 1 }),
  );
  return showScreen(
    <Toasts>
      <ExaminationCandidates id="exm_1" scopes={["examinations:write"]} />
    </Toasts>,
  );
}

/** platform/staff-interface/actions#Candidate taken off a draft by mistake */
test("a candidate removed from a draft by mistake comes back with their own room, additional time, and context", async () => {
  const entries = "/v1/examinations/exm_1/entries";
  const held: Entry = {
    ...entryOf("Ani", "absent"),
    room: "Lab 2",
    additional_seconds: { test: 1800 },
    context_values: { SUBJECT: { base: { string: "physics" } } },
  };
  const again = { ...held, id: "again" };
  let isRemoved = false;
  const sent: unknown[] = [];
  const { host } = draftOf((path, body) => {
    if (body !== undefined) {
      sent.push(JSON.parse(body));
    }
    if (path === `${entries}/Ani`) {
      isRemoved = true;
      return new Response(null, { status: 204 });
    }
    return path === entries && body !== undefined
      ? { added: [again] }
      : path === `${entries}/again`
        ? Response.json(again, { headers: { ETag: '"1"' } })
        : path.startsWith(entries)
          ? { data: isRemoved ? [] : [held] }
          : undefined;
  });
  const remove = await shownButton(host, WORDS.removeCandidate("Ani"));
  settle();
  press(remove);
  press(await shownButton(host, ENGLISH.undo));
  await expect
    .poll(() => sent)
    .toEqual([
      { candidate_records: ["Ani"], room: "Lab 2" },
      {
        context_values: { SUBJECT: { base: { string: "physics" } } },
        additional_seconds: { test: 1800 },
      },
    ]);
});

test("the room of a candidate says why it is not read", async () => {
  const entries = "/v1/examinations/exm_1/entries";
  const { host } = draftOf((path) =>
    path === `${entries}/Ani`
      ? Response.json(
          { status: 503, code: "temporarily_unavailable", detail: "busy" },
          {
            status: 503,
            headers: { "Content-Type": "application/problem+json" },
          },
        )
      : path.startsWith(entries)
        ? { data: [entryOf("Ani", "absent")] }
        : undefined,
  );
  (await shownButton(host, WORDS.roomOf("Ani"))).click();
  await expect
    .poll(() => host.querySelector("[popover]:popover-open")?.textContent)
    .toContain(ENGLISH.problems.temporarily_unavailable);
});

const YEAR_12 = { id: "grp_1", name: "Year 12" };

test("Enter pressed twice at once on the choice of a group adds none", async () => {
  const sent: string[] = [];
  const { host } = draftOf((path, body) => {
    if (body !== undefined) {
      sent.push(path);
    }
    return path.startsWith("/v1/groups")
      ? { data: [YEAR_12] }
      : path.includes("/entries")
        ? { data: [], added: [] }
        : undefined;
  });
  const opener = await shownButton(host, WORDS.addGroup);
  // The groups are there at once from the second time on.
  opener.click();
  await shownButton(host, YEAR_12.name);
  await userEvent.keyboard("{Escape}");
  opener.focus();
  const start = performance.now();
  pressEnterAt(start);
  await expect
    .poll(() => document.activeElement?.textContent)
    .toBe(YEAR_12.name);
  pressEnterAt(start);
  await drawn();
  expect(sent).toEqual([]);
});

test("the groups are read once their choice is opened, and asked for again there once they were refused", async () => {
  let isBusy = true;
  const asked: string[] = [];
  const { host } = draftOf((path) => {
    asked.push(path);
    return !path.startsWith("/v1/groups")
      ? path.includes("/entries")
        ? { data: [entryOf("Ani", "absent")] }
        : undefined
      : isBusy
        ? Response.json(
            { status: 503, code: "temporarily_unavailable", detail: "busy" },
            {
              status: 503,
              headers: { "Content-Type": "application/problem+json" },
            },
          )
        : { data: [YEAR_12] };
  });
  await shownButton(host, WORDS.removeCandidate("Ani"));
  expect(asked.filter((path) => path.startsWith("/v1/groups"))).toEqual([]);

  press(await shownButton(host, WORDS.addGroup));
  const again = await shownButton(host, ENGLISH.retry);
  isBusy = false;
  press(again);
  const group = await shownButton(host, YEAR_12.name);
  expect(group.closest(":popover-open")).not.toBeNull();
});

/** platform/staff-interface/actions#Group of another room's candidates */
test("a group refused for its candidates of other rooms says so, and whom to ask", async () => {
  const { host } = draftOf((path, body) =>
    path.startsWith("/v1/groups")
      ? { data: [YEAR_12] }
      : path.endsWith("/entries") && body !== undefined
        ? groupOfOtherRooms()
        : path.includes("/entries")
          ? { data: [] }
          : undefined,
  );
  press(await shownButton(host, WORDS.addGroup));
  press(await shownButton(host, YEAR_12.name));
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(WORDS.groupOfOtherRooms);
});

/** platform/staff-interface/actions#Group of another room's candidates */
test.for([
  [
    "for its candidates of other rooms",
    "tst_1",
    groupOfOtherRooms,
    WORDS.notEnteredOfOtherRooms(YEAR_12.name),
  ],
  [
    "since the platform is out of reach",
    "tst_2",
    () => Promise.reject(new TypeError("Failed to fetch")),
    WORDS.notEntered(YEAR_12.name),
  ],
] as const)(
  "a group not entered as its examination is created, %s, is said there",
  async ([, chosen, answer, said]) => {
    answerRequests((path, body) =>
      path.endsWith("/entries")
        ? answer()
        : body !== undefined
          ? { id: "exm_1", title: "Mars", state: "draft" }
          : path === `/v1/tests/${chosen}`
            ? { id: chosen, title: "Mars", version: 1, parts: [] }
            : { data: path.startsWith("/v1/groups") ? [YEAR_12] : [] },
    );
    window.history.replaceState(null, "", `/examinations/new?test=${chosen}`);
    onTestFinished(() => window.history.replaceState(null, "", "/"));
    const { host } = showScreen(
      <Toasts>
        <NewExamination scopes={["examinations:write"]} />
      </Toasts>,
    );
    press(await shownButton(host, WORDS.whom));
    await userEvent.click(page.getByRole("checkbox", { name: YEAR_12.name }));
    press(buttonOf(host, WORDS.submitCreate));
    await expect.poll(() => host.textContent).toContain(said);
    expect(window.location.pathname).toBe("/examinations/exm_1");
  },
);

/**
 * Saves what the questions read of Ani, whose entry holds `values`, once
 * `change` has entered something else: the page, and the changes that were
 * sent.
 */
async function savedValues(
  values: NonNullable<Entry["context_values"]>,
  change?: () => Promise<void>,
) {
  const entries = "/v1/examinations/exm_1/entries";
  const held: Entry = {
    ...entryOf("Ani", "absent"),
    context_values: values,
  };
  const sent: unknown[] = [];
  const { host } = draftOf((path, body) => {
    if (path === `${entries}/Ani`) {
      if (body !== undefined) {
        sent.push(JSON.parse(body));
      }
      return Response.json(held, { headers: { ETag: '"1"' } });
    }
    return path.startsWith(entries) ? { data: [held] } : undefined;
  });
  (await shownButton(host, WORDS.entryContextOf("Ani"))).click();
  const save = await shownButton(host, ENGLISH.save);
  await change?.();
  press(save);
  await expect.poll(() => sent).toHaveLength(1);
  await drawn();
  return { host, sent };
}

/**
 * The buttons beside Ani, entered in a draft that says `says` of its test,
 * and the tests that were asked for to show them.
 */
async function controlsOf(says: Partial<ExaminationInFull>) {
  const asked: string[] = [];
  const { host } = draftOf((path) => {
    if (path.startsWith("/v1/tests")) {
      asked.push(path);
    }
    return path.includes("/entries")
      ? { data: [entryOf("Ani", "absent")] }
      : path === "/v1/examinations/exm_1"
        ? { ...DRAFT, entries: 1, ...says }
        : undefined;
  });
  await shownButton(host, WORDS.roomOf("Ani"));
  await drawn();
  const shown = [...host.querySelectorAll("li button")].map(
    (button) => button.ariaLabel,
  );
  return { shown, asked };
}

/** What stands in the row of Ani whatever the test declares. */
const ROW = [
  WORDS.roomOf("Ani"),
  WORDS.additionalTimeFor("Ani"),
  WORDS.removeCandidate("Ani"),
];

/** platform/staff-interface/examinations#Test without context variables */
test("the row of an entry speaks of nothing that questions read where the test declares no context variable", async () => {
  const { shown, asked } = await controlsOf({
    declares_context_variables: false,
  });
  expect(shown).toEqual(ROW);
  expect(asked).toEqual([]);
});

/** platform/staff-interface/examinations#Entries of a test that declares a context variable */
/** platform/staff-interface/examinations#Entries while the kernel is out of reach */
test.for([
  ["that its test declares context variables", true],
  ["nothing of its test", undefined],
] as const)(
  "an examination that says %s has each control of an entry from the start, and asks for no test",
  async ([, declares]) => {
    const { shown, asked } = await controlsOf(
      declares === undefined ? {} : { declares_context_variables: declares },
    );
    expect(shown).toEqual(ROW.toSpliced(2, 0, WORDS.entryContextOf("Ani")));
    expect(asked).toEqual([]);
  },
);

/** platform/staff-interface/examinations#Value of a test that declares none any more */
test("the values of an entry stand in their fields once they are saved", async () => {
  const { host } = await savedValues({
    SUBJECT: { base: { string: "physics" } },
  });
  expect(
    [...host.querySelectorAll<HTMLInputElement>("[popover] input")].map(
      ({ value }) => value,
    ),
  ).toEqual(["SUBJECT", "physics"]);
});

test("a value of an entry that is changed through the API alone stays as the others are saved", async () => {
  const { host, sent } = await savedValues(
    {
      SPAN: { base: { duration: "PT1H" } },
      SUBJECT: { base: { string: "physics" } },
    },
    () => page.getByLabelText(ENGLISH.context.variableValue).fill("biology"),
  );
  expect(host.textContent).toContain(ENGLISH.context.others("SPAN"));
  expect(sent).toEqual([
    { context_values: { SUBJECT: { base: { string: "biology" } } } },
  ]);
});

test("a value of an entry that is given another type is rid of the one before", async () => {
  const { sent } = await savedValues({ LEVEL: { base: { string: "4" } } }, () =>
    page.getByLabelText(ENGLISH.context.variableType).selectOptions("integer"),
  );
  expect(sent).toEqual([
    { context_values: { LEVEL: { base: { string: null, integer: 4 } } } },
  ]);
});

/**
 * What is opened by the button that gives Ani time of their own, whose
 * attempt has started or not, in a test of the part "Moons", and what it
 * sends.
 */
async function ownTime(attempts: number, seconds?: number) {
  const entries = "/v1/examinations/exm_1/entries";
  const held: Entry = {
    ...entryOf("Ani", attempts === 0 ? "absent" : "admitted", attempts),
    ...(seconds === undefined ? {} : { additional_seconds: { P1: seconds } }),
  };
  const sent: unknown[] = [];
  const { host } = draftOf((path, body) => {
    if (path === `${entries}/Ani`) {
      if (body !== undefined) {
        sent.push(JSON.parse(body));
      }
      return Response.json(held, { headers: { ETag: '"1"' } });
    }
    return path.startsWith(entries)
      ? { data: [held] }
      : path.startsWith("/v1/tests/")
        ? { parts: [{ identifier: "P1", title: "Moons", sections: [] }] }
        : undefined;
  });
  (await shownButton(host, WORDS.additionalTimeFor("Ani"))).click();
  const opened = () => host.querySelector("[popover]:popover-open");
  await expect
    .poll(() => opened()?.textContent)
    .toContain(attempts === 0 ? ENGLISH.save : "started");
  return { opened, sent };
}

/** platform/staff-interface/examinations#Seven and a half minutes more for one candidate */
test("a candidate is given time of their own by the button named for it, which asks for no context variable", async () => {
  const { opened, sent } = await ownTime(0);
  const [field, ...others] =
    opened()?.querySelectorAll<HTMLInputElement>("input") ?? [];
  if (field === undefined) {
    throw new Error("a time is entered for the part");
  }
  expect(others).toEqual([]);
  expect(field.labels?.[0]?.textContent).toBe(WORDS.additionalTimeOf("Moons"));
  await userEvent.fill(field, "7:30");
  press(await shownButton(document.body, ENGLISH.save));
  await expect.poll(() => sent).toEqual([{ additional_seconds: { P1: 450 } }]);
});

/** platform/staff-interface/examinations#Own time once the attempt has started */
test.for([
  [450, `${WORDS.additionalTimeFixed}Moons: 7:30`],
  [undefined, WORDS.noAdditionalTime],
] as const)(
  "once the attempt has started with %s seconds of their own, the button shows that and takes no other",
  async ([seconds, said]) => {
    const { opened } = await ownTime(1, seconds);
    expect(opened()?.textContent).toBe(said);
    expect(opened()?.querySelector("input, button")).toBeNull();
  },
);
