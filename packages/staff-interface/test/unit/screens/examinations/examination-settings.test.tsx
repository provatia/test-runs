import type {
  CohortScore,
  ExaminationInFull,
  Scope,
  Test,
} from "@provatia/platform-client";
import { expect, onTestFinished, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ReadsOfScreen } from "../../../../src/api/reads.tsx";
import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ChangeExamination } from "../../../../src/screens/examinations/change.tsx";
import { ExaminationScreen } from "../../../../src/screens/examinations/examination.tsx";
import { NewExamination } from "../../../../src/screens/examinations/new.tsx";
import { Publication } from "../../../../src/screens/examinations/publication.tsx";
import { FixedByPublication } from "../../../../src/screens/examinations/settings/fixed.tsx";
import {
  creationOf,
  likenessOf,
} from "../../../../src/screens/examinations/settings/settings.ts";
import { shownTime } from "../../../../src/time/shown.ts";
import {
  answerRequests,
  buttonOf,
  drawn,
  heldAnswer,
  press,
  refused,
  shownButton,
  showScreen,
} from "../../../support.tsx";
import {
  COORDINATOR,
  DRAFT,
  EMPTY_ROOM,
  READ_ONCE,
  refusal,
  roomWith,
} from "./support.ts";

const WORDS = EXAMINATIONS.examinations;

/** The test of SIMAK UI, of the parts `math` and `english`. */
const SIMAK: Test = {
  id: "tst_1",
  title: "SIMAK UI",
  version: 1,
  outcomes: [],
  parts: [
    { identifier: "math", title: "Matematika Dasar", sections: [] },
    { identifier: "english", title: "Bahasa Inggris", sections: [] },
  ],
  timed_units: [],
  candidate_needs: { parts: [], scores: [] },
  device_check: "none",
  shows_solutions: true,
  draws_items: false,
  created_at: "2027-01-02T07:05:00Z",
  created_by: "Ani",
};

/** The same, whose author lets no solution be shown. */
const UNSOLVED: Test = { ...SIMAK, shows_solutions: false };

/**
 * The settings screen of `examination`, of the test `held`, shown to a staff
 * member with `scopes`.
 */
async function settingsShown(
  scopes: readonly Scope[],
  examination = DRAFT,
  held = SIMAK,
): Promise<HTMLElement> {
  answerRequests((path) =>
    path.startsWith("/v1/tests/tst_1")
      ? held
      : path === "/v1/groups"
        ? { data: [] }
        : examination,
  );
  const { host } = showScreen(
    <ChangeExamination id={examination.id} scopes={scopes} />,
  );
  await expect.poll(() => host.querySelector("form") === null).toBe(false);
  return host;
}

/** The field of `host` that chooses the version of the test. */
function versionOf(host: HTMLElement): HTMLSelectElement | undefined {
  return [...host.querySelectorAll("select")].find(
    ({ labels }) => labels[0]?.textContent === WORDS.testVersion,
  );
}

/** The legends of the groups of `host` that stand in no other group. */
function groups(host: HTMLElement): readonly string[] {
  return [...host.querySelectorAll(".staff-group")]
    .filter((group) => group.parentElement?.closest(".staff-group") === null)
    .map((group) => group.querySelector("legend")?.textContent ?? "");
}

/** The labels of the radio buttons of `host`. */
function radios(host: HTMLElement): readonly string[] {
  return [...host.querySelectorAll<HTMLInputElement>("input[type=radio]")].map(
    (radio) => radio.closest("label")?.textContent ?? "",
  );
}

/** The labels of the checkboxes of `host`. */
function checkboxes(host: HTMLElement): readonly string[] {
  return [
    ...host.querySelectorAll<HTMLInputElement>("input[type=checkbox]"),
  ].map((checkbox) => checkbox.closest("label")?.textContent ?? "");
}

/** platform/staff-interface/examinations#Settings that release results, read by an invigilator */
test("an invigilator reads when results and solutions are released, and why they do not change it", async () => {
  const host = await settingsShown(["examinations:write"]);
  const text = host.textContent;
  expect(text).toContain(
    `${WORDS.released}${WORDS.releasedWhen.at_completion}${WORDS.releasedForPractice}${WORDS.cancelling.notOffered}${WORDS.releasedByReleasers}`,
  );
  expect(text).toContain(
    `${WORDS.solutionsShown}${WORDS.solutionsWhen.at_completion}${WORDS.releasedForPractice}`,
  );
  for (const label of [
    ...Object.values(WORDS.releasedWhen),
    ...Object.values(WORDS.solutionsWhen),
  ]) {
    expect(radios(host)).not.toContain(label);
  }
});

/** The fields of the form of `host`, and the button that submits it. */
function formOf(host: HTMLElement) {
  const form = host.querySelector("form");
  const title = form?.querySelector<HTMLInputElement>("input[name=title]");
  const submit = form?.querySelector<HTMLElement>("button[type=submit]");
  if (title == null || submit == null) {
    throw new Error("the form has a title and a button");
  }
  return { title, submit };
}

/** platform/staff-interface/actions#Settings saved over a slow connection */
test("settings take nothing while they are saved, and give the focus to the button that saves them again", async () => {
  const sent = heldAnswer();
  answerRequests((path, body) =>
    body !== undefined
      ? sent.answer
      : path.startsWith("/v1/tests/tst_1")
        ? SIMAK
        : { ...DRAFT, id: "exm_slow" },
  );
  const { host } = showScreen(
    <ChangeExamination id="exm_slow" scopes={["examinations:write"]} />,
  );
  await expect.poll(() => host.querySelector("form") === null).toBe(false);
  const { title, submit } = formOf(host);
  await userEvent.fill(title, "Mars, again");
  await userEvent.keyboard("{Enter}");
  await drawn();
  expect(title.closest("[inert]")).not.toBeNull();
  expect(document.activeElement).toBe(submit);

  await sent.give(...refusal(503, "temporarily_unavailable"));
  await drawn();
  expect(title.closest("[inert]")).toBeNull();
  expect(title.value).toBe("Mars, again");
  expect(document.activeElement).toBe(submit);
});

test("a new examination takes nothing while it is created and its group is entered", async () => {
  const sent = heldAnswer();
  answerRequests((path, body) =>
    body !== undefined
      ? sent.answer
      : path.startsWith("/v1/tests/tst_1")
        ? SIMAK
        : { data: [] },
  );
  window.history.replaceState(null, "", "/examinations/new?test=tst_1");
  onTestFinished(() => window.history.replaceState(null, "", "/"));
  const { host } = showScreen(
    <NewExamination
      onMeChanged={() => undefined}
      scopes={["examinations:write"]}
    />,
  );
  await expect.poll(() => host.querySelector("form") === null).toBe(false);
  press(buttonOf(host, WORDS.whom));
  await drawn();
  press(buttonOf(document.body, WORDS.later));
  await drawn();
  const { title, submit } = formOf(host);
  press(submit);
  await drawn();
  expect(title.closest("[inert]")).not.toBeNull();
  await sent.give(...refusal(503, "temporarily_unavailable"));
  await drawn();
  expect(title.closest("[inert]")).toBeNull();
});

/** platform/staff-interface/examinations#Room left out by an earlier end */
test("a time that leaves out one of a room is refused at its field, with the room's name", async () => {
  answerRequests((path, body) =>
    path.startsWith("/v1/tests/tst_1")
      ? SIMAK
      : body === undefined
        ? {
            ...DRAFT,
            id: "exm_rooms",
            rooms: [
              roomWith("Bandung 2", 0, {
                opens_at: "2027-01-11T09:00:00Z",
                closes_at: "2027-01-11T09:30:00Z",
              }),
            ],
          }
        : Response.json(
            {
              type: "about:blank",
              title: "",
              status: 422,
              code: "invalid_request",
              detail: "",
              errors: [
                {
                  field: "/rooms/0/closes_at",
                  detail: "must not be after the examination's closes_at",
                },
              ],
            },
            {
              status: 422,
              headers: { "Content-Type": "application/problem+json" },
            },
          ),
  );
  const { host } = showScreen(
    <ChangeExamination id="exm_rooms" scopes={["examinations:write"]} />,
  );
  await expect.poll(() => host.querySelector("form") === null).toBe(false);
  const { title, submit } = formOf(host);
  await userEvent.fill(title, "Mars, shorter");
  press(submit);

  await expect
    .poll(() =>
      [...host.querySelectorAll("fieldset")].flatMap((field) =>
        field.textContent.includes(WORDS.roomOutside("Bandung 2"))
          ? [field.querySelector("legend")?.textContent]
          : [],
      ),
    )
    .toEqual([WORDS.closesAt]);
  expect(host.textContent).not.toContain("must not be after");
});

/** platform/staff-interface/actions#Settings changed by two people */
test("the time a colleague gave meanwhile is shown once the settings are refused for it", async () => {
  let isChanged = false;
  answerRequests((path, body) => {
    if (path.startsWith("/v1/tests/tst_1")) {
      return SIMAK;
    }
    if (body !== undefined) {
      isChanged = true;
      return Response.json(...refusal(412, "precondition_failed"));
    }
    return Response.json(
      {
        ...DRAFT,
        id: "exm_two",
        closes_at: `2027-01-${isChanged ? "12" : "11"}T10:00:00Z`,
      },
      { headers: { ETag: isChanged ? '"2"' : '"1"' } },
    );
  });
  const { host } = showScreen(
    <ChangeExamination id="exm_two" scopes={["examinations:write"]} />,
  );
  await expect.poll(() => host.querySelector("form") === null).toBe(false);
  const closing = () =>
    [...host.querySelectorAll("fieldset")]
      .find(
        (field) =>
          field.querySelector("legend")?.textContent === WORDS.closesAt,
      )
      ?.querySelector("input")?.value;
  expect(closing()).toBe("11");
  const { title, submit } = formOf(host);
  await userEvent.fill(title, "Mars, again");
  press(submit);

  await expect.poll(closing).toBe("12");
  expect(formOf(host).title.value).toBe("Mars, again");
});

/** platform/staff-interface/examinations#Published while its settings are changed */
test("settings entered while the examination is published are saved once pressed again, without what no longer changes", async () => {
  const saves: unknown[] = [];
  answerRequests((path, body) => {
    if (path.startsWith("/v1/tests/tst_1")) {
      return SIMAK;
    }
    if (body !== undefined) {
      saves.push(JSON.parse(body));
      if (saves.length === 1) {
        return Response.json(...refusal(409, "examination_published"));
      }
    }
    return {
      ...DRAFT,
      id: "exm_published",
      state: saves.length === 0 ? "draft" : "published",
    };
  });
  const { host } = showScreen(
    <ChangeExamination id="exm_published" scopes={["examinations:write"]} />,
  );
  await expect.poll(() => host.querySelector("form") === null).toBe(false);
  const limit = () => host.querySelector("input[name=attempt_limit]");
  const { title, submit } = formOf(host);
  await userEvent.fill(limit() ?? title, "3");
  await userEvent.fill(title, "Mars, again");
  press(submit);
  await expect.poll(limit).toBeNull();
  expect(host.querySelector("[role=alert]")?.textContent).toContain(
    ENGLISH.problems.examination_published,
  );
  expect(host.textContent).toContain(`${WORDS.attemptLimit}: 1`);
  expect(formOf(host).title.value).toBe("Mars, again");
  press(formOf(host).submit);
  await expect
    .poll(() => window.location.pathname)
    .toBe("/examinations/exm_published");
  expect(saves).toEqual([
    { title: "Mars, again", attempt_limit: 3 },
    { title: "Mars, again" },
  ]);
});

/** platform/staff-interface/actions#Times changed by two people */
test("a time changed over a colleague's stays and says so at its field alone, beside the title the colleague gave", async () => {
  let kept: ExaminationInFull = { ...DRAFT, id: "exm_times" };
  let changes = 0;
  answerRequests((path, body, headers) => {
    if (path.startsWith("/v1/tests/tst_1")) {
      return SIMAK;
    }
    if (body !== undefined) {
      if (headers.get("if-match") !== `"${String(changes)}"`) {
        return Response.json(...refusal(412, "precondition_failed"));
      }
      kept = { ...kept, ...(JSON.parse(body) as object) };
      changes += 1;
    }
    return Response.json(kept, {
      headers: { ETag: `"${String(changes)}"` },
    });
  });
  const { host } = showScreen(
    <ChangeExamination id="exm_times" scopes={["examinations:write"]} />,
  );
  await expect.poll(() => host.querySelector("form") === null).toBe(false);
  const closing = [...host.querySelectorAll("fieldset")].find(
    (field) => field.querySelector("legend")?.textContent === WORDS.closesAt,
  );
  const day = closing?.querySelector("input");
  if (closing === undefined || day == null) {
    throw new Error("the closing has no field");
  }
  await userEvent.fill(day, "13");
  kept = { ...kept, title: "Mars, again", closes_at: "2027-01-12T10:00:00Z" };
  changes = 1;
  press(formOf(host).submit);

  await expect
    .poll(() => closing.textContent)
    .toContain(ENGLISH.changedMeanwhile());
  expect(day.value).toBe("13");
  expect(formOf(host).title.value).toBe("Mars, again");
  expect(host.textContent.split(ENGLISH.changedMeanwhile())).toHaveLength(2);
  await expect.poll(() => closing.contains(document.activeElement)).toBe(true);

  press(formOf(host).submit);
  await expect
    .poll(() => window.location.pathname)
    .toBe("/examinations/exm_times");
  expect(kept.title).toBe("Mars, again");
  expect(kept.closes_at.slice(0, 10)).toBe("2027-01-13");
});

/** platform/staff-interface/examinations#Published examination put off by a day */
test("the page of an examination whose times are changed leads to printing its slips again", async () => {
  let kept: ExaminationInFull = {
    ...DRAFT,
    id: "exm_moved",
    state: "published",
    entries: 4,
  };
  answerRequests((path, body) => {
    kept = { ...kept, ...(JSON.parse(body ?? "{}") as object) };
    return path.startsWith("/v1/tests/tst_1") ? SIMAK : kept;
  });
  const { host, show } = showScreen(
    <ChangeExamination id="exm_moved" scopes={["examinations:write"]} />,
  );
  await expect.poll(() => host.querySelector("form") === null).toBe(false);
  await userEvent.fill(formOf(host).title, "Mars, again");
  press(formOf(host).submit);
  await expect
    .poll(() => window.location.pathname)
    .toBe("/examinations/exm_moved");
  expect(window.location.search).toBe("");

  show(null);
  show(<ChangeExamination id="exm_moved" scopes={["examinations:write"]} />);
  await expect.poll(() => host.querySelector("form") === null).toBe(false);
  await userEvent.fill(
    page
      .getByRole("group", { name: WORDS.closesAt })
      .getByLabelText(ENGLISH.time.parts.day),
    "12",
  );
  press(formOf(host).submit);
  await expect.poll(() => window.location.search).not.toBe("");

  const { formerTimes, printAgain, printedBefore } = EXAMINATIONS.rooms;
  show(<ExaminationScreen id="exm_moved" me={COORDINATOR} />);
  await expect
    .poll(() => host.textContent)
    .toContain(`${printedBefore(formerTimes)}${printAgain(4)}`);
  const again = page.getByRole("link", { name: printAgain(4) });
  expect(again.element().getAttribute("href")).toBe(
    "/examinations/exm_moved/access-codes",
  );
});

/** platform/staff-interface/examinations#End set earlier than candidates were told */
test("an end set earlier than candidates were told says who loses an attempt or a choice by it, before it is saved", async () => {
  const paths = answerRequests((path) =>
    path.endsWith("/observation/counts")
      ? {
          ...EMPTY_ROOM,
          completed: 4,
          may_start_again: 3,
          may_cancel_result: 2,
        }
      : path.startsWith("/v1/tests/tst_1")
        ? SIMAK
        : { ...DRAFT, state: "published", entries: 4 },
  );
  const { host } = showScreen(
    <ChangeExamination id={DRAFT.id} scopes={["examinations:write"]} />,
  );
  await expect.poll(() => host.querySelector("form") === null).toBe(false);
  const said = [
    WORDS.endKeepsOut(3),
    WORDS.closeKeepsResults(2),
    WORDS.tellEarlierEnd,
  ].join(" ");
  const enterYear = (year: string) =>
    userEvent.fill(
      page
        .getByRole("group", { name: WORDS.closesAt })
        .getByLabelText(ENGLISH.time.parts.year),
      year,
    );
  const year = new Date(DRAFT.closes_at).getFullYear();

  await enterYear(String(year + 1));
  await drawn();
  expect(paths().some((path) => path.endsWith("/counts"))).toBe(false);
  await enterYear(String(year - 1));
  await expect.poll(() => host.textContent).toContain(said);
  await enterYear(String(year));
  await expect.poll(() => host.textContent).not.toContain(said);
});

/** platform/staff-interface/actions#Topic changed by two people */
test("a title changed over a colleague's says at its field what the colleague's was", async () => {
  let title = DRAFT.title;
  answerRequests((path, body) => {
    if (path.startsWith("/v1/tests/tst_1")) {
      return SIMAK;
    }
    if (body !== undefined) {
      title = "Mars, by a colleague";
      return Response.json(...refusal(412, "precondition_failed"));
    }
    return Response.json(
      { ...DRAFT, id: "exm_title", title },
      { headers: { ETag: `"${title}"` } },
    );
  });
  const { host } = showScreen(
    <ChangeExamination id="exm_title" scopes={["examinations:write"]} />,
  );
  await expect.poll(() => host.querySelector("form") === null).toBe(false);
  await userEvent.fill(formOf(host).title, "Mars, again");
  press(formOf(host).submit);
  const said = ENGLISH.changedMeanwhile("Mars, by a colleague");
  await expect.poll(() => host.textContent).toContain(said);
  expect(formOf(host).title.value).toBe("Mars, again");
  // The colleague's own title is put over nothing.
  await userEvent.fill(formOf(host).title, "Mars, by a colleague");
  await expect.poll(() => host.textContent).not.toContain(said);
});

/**
 * The settings of an examination whose title is changed to "Mars, again" on a
 * platform that carries that out, while its answer is lost. Gives what saves
 * them again, and the title, the attempts allowed, and the number of changes
 * the platform holds.
 */
async function afterLostAnswer(id: string) {
  const kept = { title: DRAFT.title, attempt_limit: 1, changes: 0 };
  answerRequests((path, body, headers) => {
    if (path.startsWith("/v1/tests/tst_1")) {
      return SIMAK;
    }
    if (body !== undefined) {
      if (headers.get("if-match") !== `"${String(kept.changes)}"`) {
        return Response.json(...refusal(412, "precondition_failed"));
      }
      Object.assign(kept, JSON.parse(body));
      kept.changes += 1;
      if (kept.changes === 1) {
        return Promise.reject(new TypeError("Failed to fetch"));
      }
    }
    const { changes, ...settings } = kept;
    return Response.json(
      { ...DRAFT, id, ...settings },
      { headers: { ETag: `"${String(changes)}"` } },
    );
  });
  const { host } = showScreen(
    <ChangeExamination id={id} scopes={["examinations:write"]} />,
  );
  await expect.poll(() => host.querySelector("form") === null).toBe(false);
  const save = async (title: string) => {
    await userEvent.fill(formOf(host).title, title);
    press(formOf(host).submit);
  };
  await save("Mars, again");
  await expect.poll(() => host.querySelector("[role=alert]")).not.toBeNull();
  return { host, kept, save };
}

/** platform/staff-interface/actions#Settings saved, and the answer lost */
test("settings whose answer was lost are saved once pressed again, and not said to be changed meanwhile", async () => {
  const { kept, save } = await afterLostAnswer("exm_lost");
  await save("Mars, again");
  await expect
    .poll(() => window.location.pathname)
    .toBe("/examinations/exm_lost");
  expect(kept).toMatchObject({ title: "Mars, again", changes: 1 });
});

/** platform/staff-interface/actions#Settings changed again after a lost answer */
test("settings changed again after a lost answer are saved at the first press, on the change that was made", async () => {
  const { kept, save } = await afterLostAnswer("exm_again");
  await save("Mars, at last");
  await expect
    .poll(() => window.location.pathname)
    .toBe("/examinations/exm_again");
  expect(kept).toMatchObject({ title: "Mars, at last", changes: 2 });
});

/** platform/staff-interface/actions#Another setting changed by a colleague after a lost answer */
test("a setting that a colleague changed after a change whose answer was lost is told, and not put over", async () => {
  const { host, kept, save } = await afterLostAnswer("exm_theirs");
  Object.assign(kept, { attempt_limit: 3, changes: 2 });
  await userEvent.fill(
    host.querySelector("input[name=attempt_limit]") ?? host,
    "2",
  );
  await save("Mars, again");
  await expect
    .poll(() => host.textContent)
    .toContain(ENGLISH.changedMeanwhile());
  expect(kept).toEqual({ title: "Mars, again", attempt_limit: 3, changes: 2 });

  // What was entered is saved over the colleague's once asked again.
  press(formOf(host).submit);
  await expect.poll(() => kept.attempt_limit).toBe(2);
});

/** platform/staff-interface/actions#Examination created, and the answer lost */
test("an examination whose creation was not answered is changed, and not created twice, though its change is not answered either", async () => {
  const sent: (readonly [string, string, string | null | undefined])[] = [];
  answerRequests((path, body, headers) => {
    if (body === undefined) {
      return path.startsWith("/v1/tests/tst_2")
        ? { ...SIMAK, id: "tst_2" }
        : path === "/v1/examinations/exm_new"
          ? Response.json(
              { ...DRAFT, id: "exm_new" },
              { headers: { ETag: `"${String(sent.length)}"` } },
            )
          : { data: [] };
    }
    sent.push([path, body, headers.get("idempotency-key")]);
    return sent.length % 2 === 1
      ? Promise.reject(new TypeError("Failed to fetch"))
      : { ...DRAFT, id: "exm_new", title: "SIMAK UI" };
  });
  window.history.replaceState(null, "", "/examinations/new?test=tst_2");
  onTestFinished(() => window.history.replaceState(null, "", "/"));
  const { host } = showScreen(
    <NewExamination
      onMeChanged={() => undefined}
      scopes={["examinations:write"]}
    />,
  );
  await expect.poll(() => host.querySelector("form") === null).toBe(false);
  press(buttonOf(host, WORDS.whom));
  await drawn();
  press(buttonOf(document.body, WORDS.later));
  await drawn();
  const alert = () => host.querySelector("[role=alert]");
  press(formOf(host).submit);
  await expect.poll(alert).not.toBeNull();

  await userEvent.click(host.querySelector("summary") ?? host);
  await userEvent.fill(formOf(host).title, "Mars, again");
  press(formOf(host).submit);
  await expect.poll(() => sent.length).toBe(3);
  await expect.poll(alert).not.toBeNull();
  press(formOf(host).submit);
  await expect
    .poll(() => window.location.pathname)
    .toBe("/examinations/exm_new");
  const [lost, repeat, change, again] = sent;
  expect(repeat).toEqual(lost);
  expect(change?.[0]).toBe("/v1/examinations/exm_new");
  expect(JSON.parse(change?.[1] ?? "")).toMatchObject({ title: "Mars, again" });
  expect(again).toEqual(change);
  expect(sent).toHaveLength(4);
});

/** The field of `host` that limits breaks, and what describes it. */
function breaksOf(host: HTMLElement) {
  const field = host.querySelector<HTMLInputElement>(
    "input[name=break_minutes]",
  );
  return {
    field,
    description: () =>
      (field?.getAttribute("aria-describedby") ?? "")
        .split(" ")
        .map((id) => document.getElementById(id)?.textContent ?? "")
        .join(" "),
  };
}

/**
 * platform/staff-interface/examinations#No limit stated
 * platform/staff-interface/examinations#Limit stated
 */
test("the field that limits breaks is described by what follows without a limit, and with the one entered", async () => {
  // What is entered and not saved is kept for the next form of the same one.
  const host = await settingsShown(["examinations:write"], {
    ...DRAFT,
    id: "exm_breaks",
  });
  const { field, description } = breaksOf(host);
  expect(description()).toContain(WORDS.breaksOfWhom);
  expect(description()).toContain(WORDS.breaksUnlimited);

  await userEvent.fill(field ?? host, "10");
  await expect.poll(description).toContain(WORDS.breaksLimited("10"));
  expect(description()).not.toContain(WORDS.breaksUnlimited);
});

/** platform/staff-interface/examinations#No end for everyone in the settings */
test("the settings say what a test without a time limit is without an end for everyone, and with one", async () => {
  // What is entered and not saved is kept for the next form of the same one.
  const host = await settingsShown(["examinations:write"], {
    ...DRAFT,
    id: "exm_endless",
  });
  expect(host.textContent).toContain(WORDS.closesAtDescription(true));
  expect(host.textContent).toContain(WORDS.endless);

  const end = page.getByRole("group", { name: WORDS.endsAt });
  for (const [index, part] of ["11", "1", "2027", "18", "0"].entries()) {
    await userEvent.fill(end.getByRole("textbox").nth(index), part);
  }
  await expect.poll(() => host.textContent).toContain(WORDS.endsAtDescription);
  expect(host.textContent).not.toContain(WORDS.endless);
});

test("the limit of breaks of a published examination is said, and not offered", async () => {
  const host = await settingsShown(["examinations:write"], {
    ...DRAFT,
    state: "published",
    break_minutes: 10,
  });
  expect(host.textContent).toContain(WORDS.breaksLimited("10"));
  expect(breaksOf(host).field).toBeNull();
});

/** Chooses the radio button of `host` called `label`. */
async function pick(host: HTMLElement, label: string): Promise<void> {
  const radio = [
    ...host.querySelectorAll<HTMLInputElement>("input[type=radio]"),
  ].find((each) => each.closest("label")?.textContent === label);
  if (radio === undefined) {
    throw new Error(`no choice is called ${label}`);
  }
  radio.click();
  await drawn();
}

/** platform/staff-interface/examinations#Practice examination of an invigilator */
test("an invigilator has the results of a practice examination released as each ends, until it is one no more", async () => {
  const { host } = showScreen(
    <NewExamination
      onMeChanged={() => undefined}
      scopes={["examinations:write"]}
    />,
  );
  expect(host.textContent).toContain(WORDS.releasedForPractice);

  await pick(host, WORDS.admissions.automatic);
  await pick(host, WORDS.releasedWhen.at_completion);
  expect(host.textContent).not.toContain(WORDS.releasedForPractice);

  await pick(host, WORDS.admissions.invigilator);
  expect(host.textContent).toContain(
    `${WORDS.released}${WORDS.releasedWhen.by_staff}${WORDS.releasedForPractice}`,
  );
});

/** platform/staff-interface/examinations#Practice examination with solutions of an author */
test("an author who is an invigilator has solutions shown as each attempt ends, until an invigilator lets candidates in", async () => {
  const host = await settingsShown(["examinations:write", "content:read"], {
    ...DRAFT,
    // What is not saved here stays in the browser by the identifier.
    id: "exm_2",
    results_released: "by_staff",
    solutions_shown: "at_close",
  });
  await pick(host, WORDS.releasedWhen.at_completion);
  await pick(host, WORDS.solutionsWhen.at_completion);
  expect(host.textContent).not.toContain(WORDS.releasedForPractice);

  await pick(host, WORDS.admissions.invigilator);
  const text = host.textContent;
  expect(text).toContain(
    `${WORDS.released}${WORDS.releasedWhen.by_staff}${WORDS.releasedForPractice}`,
  );
  expect(text).not.toContain(WORDS.solutionsShown);
});

/**
 * platform/staff-interface/results#Practice test with explanations at once
 * platform/staff-interface/results#Release given back to staff
 */
test("the solutions are offered with a result seen at once alone, with who may learn them, and change by which attempt candidates are ranked", async () => {
  const host = await settingsShown(["examinations:write", "results:release"], {
    ...DRAFT,
    // What is not saved here stays in the browser by the identifier.
    id: "exm_3",
    attempt_limit: 3,
    results_released: "by_staff",
    solutions_shown: "at_close",
    rank: { outcomes: ["SCORE"], shown_to_candidates: true },
  });
  const { first, last } = WORDS.rankedByAttempt;
  expect(host.textContent).not.toContain(WORDS.solutionsShown);
  expect(host.textContent).toContain(last);
  expect(host.textContent).not.toContain(WORDS.rankSeenAtOnce);

  await pick(host, WORDS.releasedWhen.at_completion);
  expect(host.textContent).not.toContain(WORDS.solutionsTold);
  expect(host.textContent).toContain(`${last} ${WORDS.rankSeenAtOnce}`);

  await pick(host, WORDS.solutionsWhen.at_completion);
  expect(host.textContent).toContain(WORDS.solutionsTold);
  expect(host.textContent).toContain(`${first} ${WORDS.rankSeenAtOnce}`);

  await pick(host, WORDS.releasedWhen.by_staff);
  expect(host.textContent).not.toContain(WORDS.solutionsShown);
  expect(host.textContent).not.toContain(WORDS.solutionsTold);
});

/** platform/staff-interface/results#Test that does not allow its solutions */
test("the settings say that candidates see no solutions where the test shows none, and only where they were to see them", async () => {
  // What is not saved here stays in the browser by the identifier.
  const draft = { ...DRAFT, id: "exm_4" };
  const shown = await settingsShown(["examinations:write"], draft);
  expect(shown.textContent).not.toContain(WORDS.noSolutions);
  const host = await settingsShown(["examinations:write"], draft, UNSOLVED);
  expect(host.textContent).toContain(
    `${WORDS.noSolutions} ${WORDS.toShowSolutions}`,
  );

  const field = [...host.querySelectorAll("select")].find(
    ({ labels }) => labels[0]?.textContent === WORDS.candidatesRead,
  );
  await userEvent.selectOptions(field ?? host, "score_and_responses");
  expect(host.textContent).not.toContain(WORDS.noSolutions);
});

/** platform/staff-interface/results#Published examination whose test allows no solutions */
test.for(["published", "closed"] as const)(
  "the settings of a %s examination whose test shows no solutions say so, and neither when candidates see them nor how they would",
  async (state) => {
    const host = await settingsShown(
      ["examinations:write"],
      { ...DRAFT, id: `exm_${state}`, state },
      UNSOLVED,
    );
    expect(host.textContent).toContain(WORDS.noSolutions);
    expect(host.textContent).not.toContain(WORDS.toShowSolutions);
    expect(host.textContent).not.toContain(WORDS.solutionsShown);
  },
);

/** platform/staff-interface/results#Last look before solutions that nobody would see */
test("a draft is published once its page says whether its test shows the solutions that candidates are to see, and when they see them only where it does", async () => {
  const time = `${WORDS.solutionsShown}: ${WORDS.solutionsWhen.at_completion}`;
  const publish = WORDS.publish(DRAFT.entries);
  const page = (examination: ExaminationInFull) =>
    showScreen(
      <Publication
        examination={examination}
        read={READ_ONCE}
        onPublished={() => undefined}
      />,
    ).host;
  const reading = heldAnswer();
  const asked = answerRequests(() => reading.answer);
  const host = page(DRAFT);
  expect(asked()).toEqual(["/v1/tests/tst_1?version=1"]);
  expect(host.querySelector("button")).toBeNull();

  await reading.give(UNSOLVED);

  await shownButton(host, publish);
  expect(host.textContent).not.toContain(time);
  const [before] = host.textContent.split(publish);
  expect(before).toContain(`${WORDS.noSolutions} ${WORDS.toShowSolutions}`);

  answerRequests(() => SIMAK);
  const shown = page(DRAFT);
  await shownButton(shown, publish);
  expect(shown.textContent).toContain(time);
  expect(shown.textContent).not.toContain(WORDS.noSolutions);
});

test("a draft whose test is not read is published without what the test says", async () => {
  const asked = answerRequests(() =>
    Response.json(...refusal(503, "kernel_unavailable")),
  );
  const { host } = showScreen(
    <Publication
      examination={DRAFT}
      read={READ_ONCE}
      onPublished={() => undefined}
    />,
  );
  await shownButton(host, WORDS.publish(DRAFT.entries));
  expect(asked()).toHaveLength(1);
});

test("who may neither release results nor read the content adds no solutions to a published practice examination", async () => {
  const practice: ExaminationInFull = {
    ...DRAFT,
    state: "published",
    admitted_by: "automatic",
    candidates_read: "score",
    results_released: "at_completion",
  };
  const choices = (host: HTMLElement) =>
    [...host.querySelectorAll("option")].map(({ textContent }) => textContent);
  const solutions = WORDS.reads.score_responses_and_solutions;

  const host = await settingsShown(["examinations:write"], practice);
  expect(choices(host)).toContain(WORDS.reads.score_and_responses);
  expect(choices(host)).not.toContain(solutions);
  expect(host.textContent).toContain(WORDS.solutionsByReleasers);

  for (const scope of ["results:release", "content:read"] as const) {
    expect(
      choices(await settingsShown(["examinations:write", scope], practice)),
    ).toContain(solutions);
  }
});

/** platform/staff-interface/examinations#Settings after the first release */
test("what candidates read, the rank, and the cohort scores stay once a result is released", async () => {
  const host = await settingsShown(
    ["examinations:write", "results:release", "content:read"],
    {
      ...DRAFT,
      state: "closed",
      rank: { outcomes: ["SCORE"], shown_to_candidates: false },
      first_released_at: "2027-01-11T12:05:00Z",
    },
  );
  const text = host.textContent;
  expect(text).toContain(
    `${WORDS.candidatesRead}${WORDS.reads.score_responses_and_solutions}${WORDS.fixedByRelease}`,
  );
  expect(text).toContain(
    `${WORDS.rankInOrder}SCORE${WORDS.rankNotShown}${WORDS.noCut}${WORDS.fixedByRelease}`,
  );
  expect(text).not.toContain(WORDS.changeCohortScores);
  expect(
    [...host.querySelectorAll("label")].map(({ textContent }) => textContent),
  ).not.toContain(WORDS.candidatesRead);
  expect(() => buttonOf(host, WORDS.removeRankOutcome("SCORE"))).toThrow();
});

/** platform/staff-interface/examinations#Settings after the first release */
test("the cut of a rank, and that candidates see their rank, stay to be read once a result is released", async () => {
  const cut = { places: 5, multiple: 1.5, label: "1.5 × 5 posts" };
  const settled = async (of: object) => {
    const host = await settingsShown(["examinations:write", "content:read"], {
      ...DRAFT,
      state: "closed",
      rank: {
        outcomes: ["SCORE"],
        shown_to_candidates: true,
        cut: { ...cut, ...of },
      },
      first_released_at: "2027-01-11T12:05:00Z",
    });
    const list = [...host.querySelectorAll("ul")].find(
      (each) => each.ariaLabel === WORDS.rank,
    );
    return [...(list?.children ?? [])].map(({ textContent }) => textContent);
  };
  const facts = [
    WORDS.rankShown,
    `${WORDS.cutPlaces}: 5`,
    `${WORDS.cutMultiple}: 1.5`,
    `${WORDS.cutLabel}: 1.5 × 5 posts`,
  ];

  expect(await settled({})).toEqual(facts);
  expect(await settled({ eligible: "PASS" })).toEqual([
    ...facts,
    `${WORDS.cutEligible}: PASS`,
  ]);
});

/** platform/staff-interface/examinations#Close before the first release */
test("the settings say what can be changed until the first release, and no longer after it", async () => {
  const text = async (members: object) => {
    const closed = { ...DRAFT, state: "closed" as const, ...members };
    return (await settingsShown(["examinations:write"], closed)).textContent;
  };

  expect(await text({})).toContain(WORDS.changePurpose);
  const released = { first_released_at: "2027-01-11T12:05:00Z" };
  expect(await text(released)).not.toContain(WORDS.changePurpose);
});

/** platform/staff-interface/results#Make-up of an examination with a standardised score */
test("the settings say whom standardised scores compare, where the examination has one", async () => {
  const shown = async (method: "standardised" | "irt_2pl") => {
    const host = await settingsShown(["content:read", "examinations:write"], {
      ...DRAFT,
      cohort_scores: [{ method } as CohortScore],
    });
    return host.textContent;
  };

  expect(await shown("standardised")).toContain(WORDS.standardisedCompare);
  expect(await shown("irt_2pl")).not.toContain(WORDS.standardisedCompare);
});

/** platform/staff-interface/examinations#Scores that are one */
test("a test of one part and one section offers its total to rank by, and nothing else", async () => {
  const title = "Ulangan Matematika 7";
  const host = await settingsShown(["examinations:write"], DRAFT, {
    ...SIMAK,
    outcomes: ["SCORE", "P1", "S1"].map((identifier) => ({
      identifier,
      cardinality: "single",
      base_type: "float",
    })),
    parts: [
      { identifier: "P1", title, sections: [{ identifier: "S1", title }] },
    ],
  });
  await expect
    .poll(() =>
      [...host.querySelectorAll(".staff-inline-form option")].map(
        ({ textContent }) => textContent,
      ),
    )
    .toEqual([WORDS.chooseOutcome, ENGLISH.scores.total]);
});

/**
 * platform/staff-interface/examinations#Fifth score of a rank
 * platform/staff-interface/examinations#Every score of the test in the rank
 */
test.for([
  [6, 5, WORDS.rules["/rank/outcomes"]],
  [2, 2, WORDS.rankHasAll],
] as const)(
  "of %i scores the rank takes %i, and the button that adds the last keeps the focus and says why it adds no more",
  async ([declared, taken, said]) => {
    const host = await settingsShown(["examinations:write"], DRAFT, {
      ...SIMAK,
      outcomes: Array.from({ length: declared }, (_, index) => ({
        identifier: `S${String(index + 1)}`,
        cardinality: "single",
        base_type: "float",
      })),
    });
    const isOffered = () => host.textContent.includes(WORDS.addToRank);
    await expect.poll(isOffered).toBe(true);
    const button = buttonOf(host, WORDS.addToRank);
    const choice = () =>
      host.querySelector<HTMLSelectElement>(".staff-inline-form select");
    for (let number = 1; number <= taken; number += 1) {
      const select = choice();
      if (select === null) {
        throw new Error(`no score is offered as number ${String(number)}`);
      }
      expect(button.hasAttribute("aria-describedby")).toBe(false);
      await userEvent.selectOptions(select, `S${String(number)}`);
      button.focus();
      press(button);
      await drawn();
    }
    expect(document.activeElement).toBe(button);
    expect(
      document.getElementById(button.getAttribute("aria-describedby") ?? "")
        ?.textContent,
    ).toBe(said);
    expect(choice()).toBeNull();
    press(button);
    await drawn();
    const ranked = () =>
      [...host.querySelectorAll("ol .provatia-ordered-list-content p")].map(
        ({ textContent }) => textContent,
      );
    expect(ranked()).toHaveLength(taken);

    press(buttonOf(host, WORDS.removeRankOutcome("S1")));
    await expect
      .poll(ranked)
      .toEqual(
        Array.from(
          { length: taken - 1 },
          (_, index) => `S${String(index + 2)}`,
        ),
      );
  },
);

/** platform/staff-interface/examinations#Score chosen and not added to the rank */
test("a score chosen for the rank and not added holds the settings back and says so, until it is added", async () => {
  const bodies: unknown[] = [];
  answerRequests((path, body) => {
    if (body !== undefined) {
      bodies.push(JSON.parse(body));
    }
    return path.startsWith("/v1/tests/")
      ? {
          ...SIMAK,
          outcomes: ["S1", "S2"].map((identifier) => ({
            identifier,
            cardinality: "single",
            base_type: "float",
          })),
        }
      : DRAFT;
  });
  showScreen(<ChangeExamination id="exm_1" scopes={["examinations:write"]} />);
  const select = page.getByLabelText(WORDS.rankOutcome);
  await userEvent.selectOptions(select, "S2");
  const add = page.getByRole("button", { name: WORDS.addToRank });
  await expect.element(add).toHaveAccessibleDescription(WORDS.rankAwaits("S2"));
  await userEvent.click(page.getByRole("button", { name: ENGLISH.save }));
  await drawn();
  expect(document.activeElement).toBe(add.element());
  expect(bodies).toEqual([]);

  await userEvent.keyboard("{Enter}");
  await expect.element(add).not.toHaveAccessibleDescription();
  await userEvent.click(page.getByRole("button", { name: ENGLISH.save }));
  await expect
    .poll(() => bodies)
    .toEqual([{ rank: { outcomes: ["S2"], shown_to_candidates: false } }]);
});

/** platform/staff-interface/examinations#Cut beside a pass mark */
test("a cut that counts any result says that who did not pass can be within it, until those who passed are chosen", async () => {
  await settingsShown(
    ["examinations:write"],
    { ...DRAFT, rank: { outcomes: ["SCORE"], shown_to_candidates: false } },
    {
      ...SIMAK,
      outcomes: [
        { identifier: "SCORE", cardinality: "single", base_type: "float" },
        { identifier: "PASS", cardinality: "single", base_type: "boolean" },
      ],
    },
  );
  await userEvent.click(page.getByRole("checkbox", { name: WORDS.cut }));
  const counted = page.getByRole("combobox", { name: WORDS.cutEligible });
  await expect
    .element(counted)
    .toHaveAccessibleDescription(WORDS.cutOfAnyResult);

  await userEvent.selectOptions(counted, ENGLISH.scores.passed);
  await expect.element(counted).not.toHaveAccessibleDescription();
});

test("the settings stand in groups in the order in which they act on a candidate", async () => {
  const host = await settingsShown([
    "examinations:write",
    "results:release",
    "content:read",
  ]);
  expect(groups(host)).toEqual([
    WORDS.safeExamBrowser,
    WORDS.admissionGroup,
    WORDS.questionScreen,
    WORDS.marking,
    WORDS.results,
    WORDS.cohortScores,
    WORDS.scoreBoard,
  ]);
});

/** Whether `host` offers a time for each part, which the test may not have. */
function offersSchedule(host: HTMLElement): boolean {
  return [...host.querySelectorAll<HTMLInputElement>("input")].some(
    (field) =>
      field.closest("label")?.textContent === WORDS.scheduled &&
      !field.disabled,
  );
}

test("another version of the test leaves the settings as they stand until it is read", async () => {
  const first = heldAnswer();
  const reads = answerRequests((path) =>
    path === "/v1/tests/tst_1"
      ? { ...SIMAK, version: 2 }
      : path.startsWith("/v1/tests/")
        ? first.answer
        : { data: [] },
  );
  window.history.replaceState(null, "", "/examinations/new?test=tst_1");
  onTestFinished(() => window.history.replaceState(null, "", "/"));
  const { host } = showScreen(
    <NewExamination
      onMeChanged={() => undefined}
      scopes={["examinations:write"]}
    />,
  );
  await expect.poll(() => host.querySelector("summary")).not.toBeNull();
  await userEvent.click(host.querySelector("summary") ?? host);
  await userEvent.selectOptions(versionOf(host) ?? host, "1");
  await expect.poll(reads).toContain("/v1/tests/tst_1?version=1");
  await drawn();
  expect(offersSchedule(host)).toBe(true);

  await first.give({ ...SIMAK, version: 2, parts: [] });
  await expect.poll(() => offersSchedule(host)).toBe(false);
});

/** platform/staff-interface/examinations#Settings shown whole */
test("the settings of an examination are shown once the version it offers is read, and with what depends on it", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  const outline = heldAnswer();
  const reads = answerRequests((path) =>
    path === "/v1/tests/tst_1?version=1"
      ? outline.answer
      : path === "/v1/tests/tst_1"
        ? { ...SIMAK, version: 2 }
        : DRAFT,
  );
  const { host } = showScreen(
    <>
      <ReadsOfScreen />
      <ChangeExamination id="exm_1" scopes={["examinations:write"]} />
    </>,
  );
  await expect.poll(reads).toContain("/v1/tests/tst_1?version=1");
  await vi.advanceTimersByTimeAsync(1000);
  await expect.poll(() => host.textContent).toContain(ENGLISH.fetching);
  expect(host.querySelector("form")).toBeNull();

  await outline.give(SIMAK);
  await expect.poll(() => host.querySelector("form")).not.toBeNull();
  expect(offersSchedule(host)).toBe(true);
  await expect.poll(() => host.textContent).not.toContain(ENGLISH.fetching);
});

/** platform/staff-interface/examinations#Settings of a test that cannot be read */
test("the settings of a test that cannot be read say so where the scores to rank by would stand, and offer to read them again", async () => {
  let isAway = true;
  answerRequests((path) =>
    path.startsWith("/v1/tests/")
      ? isAway
        ? Response.json(...refusal(503, "kernel_unavailable"))
        : {
            ...SIMAK,
            outcomes: [
              {
                identifier: "SCORE",
                cardinality: "single",
                base_type: "float",
              },
            ],
          }
      : DRAFT,
  );
  const { host } = showScreen(
    <ChangeExamination id="exm_1" scopes={["examinations:write"]} />,
  );
  await expect.poll(() => host.querySelector("form")).not.toBeNull();
  const form = host.querySelector("form");
  const rank = () =>
    [...host.querySelectorAll("fieldset")].find(
      (group) => group.querySelector("legend")?.textContent === WORDS.rank,
    );
  expect(rank()?.textContent).toContain(ENGLISH.problems.kernel_unavailable);

  isAway = false;
  press(buttonOf(host, ENGLISH.retry));
  await expect.poll(() => rank()?.textContent).toContain(WORDS.rankOutcome);
  expect(rank()?.textContent).not.toContain(
    ENGLISH.problems.kernel_unavailable,
  );
  expect(host.querySelector("form")).toBe(form);
});

test("a closed examination says which supports every candidate may turn on, and that they stay", async () => {
  const host = await settingsShown(["examinations:write"], {
    ...DRAFT,
    state: "closed",
    offered_needs: [{ support: "high-contrast" }],
  });
  expect(host.textContent).toContain(WORDS.supportsFixed("high contrast"));
  expect(checkboxes(host)).not.toContain("high contrast");
});

test("an invigilator still chooses in a closed examination whether candidates read the marker's comment, where they read their results", async () => {
  const read = async (reads: "nothing" | "score") =>
    checkboxes(
      await settingsShown(["examinations:write"], {
        ...DRAFT,
        state: "closed",
        candidates_read: reads,
        first_released_at: "2027-01-12T02:00:00Z",
      }),
    );
  expect(await read("score")).toEqual([WORDS.commentsShown]);
  expect(await read("nothing")).toEqual([]);
});

test("an invigilator reads whether results are issued as score reports, and why they do not change it", async () => {
  const host = await settingsShown(["examinations:write"]);
  expect(host.textContent).toContain(
    `${WORDS.scoreReports}${WORDS.reportsOff}${WORDS.releasedByReleasers}`,
  );
  expect(host.textContent).not.toContain(WORDS.reportsIssued);
});

test("who may release results issues results as score reports", async () => {
  const host = await settingsShown(["examinations:write", "results:release"]);
  const reports = [...host.querySelectorAll("label")].find((label) =>
    label.textContent.includes(WORDS.reportsIssued),
  );
  expect(reports?.querySelector("input[type=checkbox]")).not.toBeNull();
  expect(host.textContent).toContain(WORDS.reportsDescription);
});

test("who may release results chooses when the solutions are seen", async () => {
  const host = await settingsShown(["examinations:write", "results:release"]);
  expect(radios(host)).toEqual(
    expect.arrayContaining([
      WORDS.solutionsWhen.at_close,
      WORDS.solutionsWhen.at_completion,
    ]),
  );
});

test("an examination published in Safe Exam Browser shows its keys, its Config Key, and the save of its configuration", async () => {
  const published: ExaminationInFull = {
    ...DRAFT,
    admitted_by: "invigilator",
    state: "published",
    delivery: "dlv_1",
    safe_exam_browser: true,
    browser_exam_keys: ["d4".repeat(32)],
    config_key: "b7".repeat(32),
  };
  const host = await settingsShown(["examinations:write"], published);
  const text = host.textContent;
  expect(text).toContain(WORDS.safeExamBrowserOn);
  expect(text).toContain(WORDS.saveConfiguration);
  expect(text).toContain("b7".repeat(32));
  expect(buttonOf(host, ENGLISH.handover.copyKey)).toBeDefined();
  const keys = host.querySelector("textarea");
  expect(keys?.value).toBe("d4".repeat(32));
});

/** platform/staff-interface/examinations#Browser Exam Key taken out */
test("a key taken out of a published examination is said to pause whoever writes with it, and one that is added nothing", async () => {
  const [old, other, added] = [
    "d4".repeat(32),
    "e5".repeat(32),
    "f6".repeat(32),
  ];
  const host = await settingsShown(["examinations:write"], {
    ...DRAFT,
    state: "published",
    safe_exam_browser: true,
    browser_exam_keys: [old, other],
  });
  const keys = page.getByRole("textbox", { name: WORDS.browserExamKeys });
  const said = async (entered: string) => {
    await userEvent.fill(keys, entered);
    return host.textContent.includes(WORDS.browserExamKeyTakenOut);
  };
  expect(host.textContent).not.toContain(WORDS.browserExamKeyTakenOut);
  expect(await said(`${added}\n${other}`)).toBe(true);
  expect(await said(`${other}\n${old.toUpperCase()}\n${added}`)).toBe(false);
});

/** platform/staff-interface/examinations#Title changed once score reports are issued */
test.for([
  ["released as reports", true, { first_released_at: "2027-01-11T12:05:00Z" }],
  [
    "released without one",
    false,
    { first_released_at: "2027-01-11T12:05:00Z" },
  ],
  ["not released", true, {}],
] as const)(
  "another title is said to withdraw the score reports only where they are issued: %s",
  async ([, reports, released]) => {
    const host = await settingsShown(["examinations:write"], {
      ...DRAFT,
      state: "closed",
      score_reports: reports,
      ...released,
    });
    const said = () =>
      host.textContent.includes(WORDS.reportsRetitled(reports));
    expect(said()).toBe(false);
    const title = host.querySelector<HTMLInputElement>("[name=title]");
    await userEvent.fill(title ?? host, "Mars, again");
    expect(said()).toBe(reports && "first_released_at" in released);
  },
);

/** platform/staff-interface/examinations#Score reports turned off once some are issued */
test.for([true, false])(
  "score reports turned off are said to leave valid those issued, once a result is released: %s",
  async (isReleased) => {
    const host = await settingsShown(
      ["examinations:write", "results:release"],
      {
        ...DRAFT,
        state: "closed",
        score_reports: true,
        ...(isReleased ? { first_released_at: "2027-01-11T12:05:00Z" } : {}),
      },
    );
    expect(host.textContent).not.toContain(WORDS.reportsStay);
    await userEvent.click(
      page.getByRole("checkbox", { name: WORDS.reportsIssued }),
    );
    expect(host.textContent.includes(WORDS.reportsStay)).toBe(isReleased);
  },
);

/** platform/safe-exam-browser#Keys computed before the publication */
test("a draft taken in Safe Exam Browser offers its configuration to save before its keys are listed", async () => {
  const draft: ExaminationInFull = {
    ...DRAFT,
    admitted_by: "invigilator",
    safe_exam_browser: true,
  };
  const host = await settingsShown(["examinations:write"], draft);
  const text = host.textContent;
  const buttons = [...host.querySelectorAll("button")].map(
    (button) => button.textContent,
  );
  expect(buttons).toContain(WORDS.saveConfiguration);
  expect(text).toContain(WORDS.browserExamKeysDescription);
  expect(text).not.toContain(WORDS.configKey);
  expect(host.querySelector("textarea")?.value).toBe("");
});

test("a draft is asked for no Browser Exam Key before it is saved as taken in Safe Exam Browser", async () => {
  const host = await settingsShown(["examinations:write"], {
    ...DRAFT,
    admitted_by: "invigilator",
  });
  await userEvent.click(
    page.getByRole("checkbox", { name: WORDS.inSafeExamBrowser }),
  );
  expect(host.textContent).toContain(WORDS.browserExamKeysLater);
  expect(host.querySelector("textarea")).toBeNull();
});

/** platform/safe-exam-browser#Old key beside a new one */
test("a Browser Exam Key that is refused is named at its field, by what is wrong with it", async () => {
  const draft: ExaminationInFull = {
    ...DRAFT,
    admitted_by: "invigilator",
    safe_exam_browser: true,
    browser_exam_keys: ["d4".repeat(32)],
  };
  const host = await settingsShown(["examinations:write"], draft);
  answerRequests((_, body) =>
    body === undefined
      ? draft
      : refused(422, "invalid_request", ["/browser_exam_keys/1"]),
  );
  const keys = host.querySelector("textarea");
  if (keys === null) {
    throw new Error("the draft lists its Browser Exam Keys in a field");
  }
  for (const [second, said] of [
    ["d4".repeat(32), WORDS.browserExamKeyOutdated(2)],
    ["d4", WORDS.rules["/browser_exam_keys"]],
  ] as const) {
    await userEvent.fill(keys, `${"e5".repeat(32)}\n\n${second}`);
    press(buttonOf(host, ENGLISH.save));
    await expect
      .poll(() => keys.closest(".provatia-field")?.textContent)
      .toContain(said);
    expect(host.querySelector("[lang=en]")).toBeNull();
  }
});

test.each([
  ["configuration_not_served", WORDS.configurationRule],
  ["no_quit_password", EXAMINATIONS.quitPassword.lost],
] as const)(
  "a configuration of Safe Exam Browser refused as %s says why",
  async (code, said) => {
    const draft: ExaminationInFull = { ...DRAFT, safe_exam_browser: true };
    const host = await settingsShown(["examinations:write"], draft);
    answerRequests(() => refused(409, code));
    press(buttonOf(host, WORDS.saveConfiguration));
    await expect
      .poll(() => host.querySelector("[role=alert]")?.textContent)
      .toBe(said);
  },
);

test("the settings of a draft in Safe Exam Browser offer its quit password to a role that invigilates alone", async () => {
  const draft: ExaminationInFull = {
    ...DRAFT,
    admitted_by: "invigilator",
    safe_exam_browser: true,
  };
  const { show } = EXAMINATIONS.quitPassword;
  const invigilates = await settingsShown(
    ["examinations:write", "invigilation:write"],
    draft,
  );
  expect(invigilates.textContent).toContain(show);
  const other = await settingsShown(["examinations:write"], draft);
  expect(other.textContent).toContain(WORDS.saveConfiguration);
  expect(other.textContent).not.toContain(show);
});

/** platform/attempt-settings#Schedule of a part the test does not hold */
test("the times of each test part are entered by part, and a refusal is shown at the part and the time it names", async () => {
  const sent: unknown[] = [];
  const fetching = vi
    .spyOn(window, "fetch")
    .mockImplementation(async (input, init) => {
      const request = new Request(
        input instanceof Request ? input : new URL(input, window.location.href),
        init,
      );
      const { pathname } = new URL(request.url);
      if (request.method !== "PATCH") {
        return Response.json(
          pathname === "/v1/tests/tst_1"
            ? SIMAK
            : pathname === "/v1/tests"
              ? // The latest version of the test has another title.
                { data: [] }
              : { ...DRAFT, test_title: "SIMAK UI 2026" },
        );
      }
      sent.push(await request.json());
      return Response.json(
        {
          type: "about:blank",
          title: "Unprocessable Content",
          status: 422,
          code: "invalid_request",
          detail: "the request has invalid fields, which errors lists",
          errors: [
            { field: "/part_schedule/0/test_part", detail: "names math" },
            { field: "/part_schedule/1/opens_at", detail: "is required" },
          ],
        },
        {
          status: 422,
          headers: { "Content-Type": "application/problem+json" },
        },
      );
    });
  onTestFinished(() => fetching.mockRestore());
  const { host } = showScreen(<ChangeExamination id="exm_1" scopes={[]} />);
  const scheduled = () =>
    [...host.querySelectorAll("label")]
      .find((label) => label.textContent.includes(WORDS.scheduled))
      ?.querySelector("input");
  // Enabled once the test's parts are read.
  await expect.poll(() => scheduled()?.disabled).toBe(false);
  press(scheduled() ?? host);
  await drawn();
  const legends = [
    ...host.querySelectorAll(".staff-group .staff-group > legend"),
  ].map((legend) => legend.textContent);
  expect(legends).toEqual(
    expect.arrayContaining(["Matematika Dasar", "Bahasa Inggris"]),
  );

  press(buttonOf(host, ENGLISH.save));

  await expect.poll(() => sent.length).toBe(1);
  expect(sent[0]).toEqual({
    part_schedule: [{ test_part: "math" }, { test_part: "english" }],
  });
  await expect
    .poll(() => host.textContent)
    .toContain(WORDS.scheduleRules.testPart);
  expect(host.textContent).toContain(WORDS.scheduleRules.opensAt);
});

/** platform/staff-interface/examinations#Creation without the role that releases */
test("the creation of an examination offers every setting that its settings do, but its cohort scores, and each to who may give it", async () => {
  const scopes = [
    "content:read",
    "examinations:write",
    "results:release",
  ] as const;
  const settings = groups(await settingsShown(scopes));
  const { host, show } = showScreen(
    <NewExamination onMeChanged={() => undefined} scopes={scopes} />,
  );
  expect(settings).toContain(WORDS.results);
  expect(groups(host)).toEqual(
    settings.filter((title) => title !== WORDS.cohortScores),
  );
  expect(radios(host)).toContain(WORDS.releasedWhen.at_completion);
  // The sentence states what they read, and nothing states it twice.
  expect(host.textContent).not.toContain(WORDS.candidatesRead);

  show(null);
  show(
    <NewExamination
      onMeChanged={() => undefined}
      scopes={["examinations:write"]}
    />,
  );
  expect(radios(host)).not.toContain(WORDS.releasedWhen.at_completion);
  expect(host.textContent).toContain(WORDS.releasedByReleasers);
});

/** platform/staff-interface/examinations#Settings opened before a test is chosen */
test("the rank and the times of the parts say that the test comes first until one is chosen", async () => {
  const { needsTest, noRank, rank, scheduled } = WORDS;
  const offered = await settingsShown(["examinations:write"]);
  expect(offered.textContent).not.toContain(needsTest);
  expect(offered.textContent).toContain(noRank);
  const { host } = showScreen(
    <NewExamination
      onMeChanged={() => undefined}
      scopes={["examinations:write"]}
    />,
  );
  expect(host.textContent).toContain(`${rank}${needsTest}`);
  expect(host.textContent).not.toContain(noRank);
  const parts = page.elementLocator(host).getByLabelText(scheduled);
  await expect.element(parts).toBeDisabled();
  await expect
    .element(parts)
    .toHaveAccessibleDescription(`${needsTest} ${WORDS.scheduledDescription}`);
});

/** What each field of `host` asks, holds, and offers, in their order. */
function fieldsOf(host: HTMLElement): readonly string[] {
  return [
    ...host.querySelectorAll<HTMLInputElement | HTMLSelectElement>(
      "input, select, textarea",
    ),
  ].map((field) =>
    [
      field.labels?.[0]?.textContent,
      field.value,
      field instanceof HTMLSelectElement
        ? field.textContent
        : field.matches(":checked"),
    ].join(": "),
  );
}

/** Each choice that `host` offers: its field, and how it is made and undone. */
function choicesOf(host: HTMLElement) {
  const ticks = [
    ...host.querySelectorAll<HTMLInputElement>("[type=checkbox], [type=radio]"),
  ].map((field) => {
    const held = host.querySelector<HTMLInputElement>(
      `[type=radio][name="${field.name}"]:checked`,
    );
    return {
      field,
      make: () => field.click(),
      undo: () => (field.type === "radio" ? held : field)?.click(),
    };
  });
  const options = [...host.querySelectorAll("select")].flatMap((field) => {
    const { value: held } = field;
    const set = (value: string) => {
      field.value = value;
      field.dispatchEvent(new Event("change", { bubbles: true }));
    };
    return [...field.options].map(({ value }) => ({
      field,
      make: () => set(value),
      undo: () => set(held),
    }));
  });
  return [...ticks, ...options];
}

/**
 * platform/staff-interface/examinations#Setting changed and changed back
 * platform/staff-interface/examinations#Admission changed and changed back
 */
test.for<{
  readonly state: ExaminationInFull["state"];
  readonly scopes: readonly Scope[];
}>([
  { state: "draft", scopes: ["content:read", "results:release"] },
  { state: "draft", scopes: ["content:read"] },
  { state: "published", scopes: ["content:read", "results:release"] },
  { state: "published", scopes: [] },
  { state: "closed", scopes: ["content:read", "results:release"] },
])(
  "each choice in the settings of a $state examination is undone where it was made, by one with $scopes",
  async ({ state, scopes }) => {
    const at = { opens_at: DRAFT.opens_at, closes_at: DRAFT.closes_at };
    const host = await settingsShown(
      ["examinations:write", ...scopes],
      {
        ...DRAFT,
        state,
        part_schedule: SIMAK.parts.map(({ identifier }) => ({
          test_part: identifier,
          ...at,
        })),
        marking: { markers: 2, tolerance: 1, resolution: "mean" },
        candidates_may_cancel: true,
        marker_comments_shown: true,
        rank: {
          outcomes: ["SCORE"],
          shown_to_candidates: true,
          cut: { places: 3, multiple: 2, label: "Lulus" },
        },
        score_reports: true,
        score_board: true,
      },
      {
        ...SIMAK,
        outcomes: [
          { identifier: "SCORE", cardinality: "single", base_type: "float" },
        ],
      },
    );
    await drawn();
    for (const details of host.querySelectorAll("details")) {
      details.open = true;
    }
    const lost = [];
    for (const index of choicesOf(host).keys()) {
      const before = fieldsOf(host);
      const choice = choicesOf(host)[index];
      const name = choice?.field.labels?.[0]?.textContent;
      choice?.field.focus();
      choice?.make();
      await drawn();
      const isFocused = document.activeElement === choice?.field;
      choice?.undo();
      await drawn();
      if (!isFocused || fieldsOf(host).join() !== before.join()) {
        lost.push(name);
      }
    }
    expect(lost).toEqual([]);
  },
);

/** What another examination holds in the place of what {@link DRAFT} does. */
const OTHERWISE: readonly Partial<ExaminationInFull>[] = [
  { title: "Venus" },
  { opens_at: "2027-01-11T07:00:00Z" },
  { closes_at: "2027-01-11T11:00:00Z" },
  { ends_at: "2027-01-11T12:00:00Z" },
  { attempt_limit: 3 },
  { marking: { markers: 2, tolerance: 1, resolution: "mean" } },
  { marking: { markers: 2, tolerance: 2, resolution: "mean" } },
  { marking: { markers: 2, tolerance: 1, resolution: "higher" } },
  { admitted_by: "invigilator" },
  { device_check: "sound" },
  { start_code_minutes: 15 },
  { end_waits_for_answers: true },
  { time_warning_minutes: 10 },
  { break_minutes: 10 },
  {
    part_schedule: [
      {
        test_part: "math",
        opens_at: DRAFT.opens_at,
        closes_at: DRAFT.closes_at,
      },
    ],
  },
  { offered_needs: [{ support: "high-contrast" }] },
  { results_released: "by_staff" },
  { solutions_shown: "at_close" },
  { candidates_read: "score" },
  { candidates_may_cancel: true },
  { marker_comments_shown: true },
  { rank: { outcomes: ["SCORE"], shown_to_candidates: false } },
  { score_reports: true },
  { score_board: true },
  { safe_exam_browser: true },
  { safe_exam_browser: true, browser_exam_keys: ["d4".repeat(32)] },
];

/** platform/staff-interface/examinations#Settings of a published and of a closed examination */
test.for(["draft", "published", "closed"] as const)(
  "the settings of a %s examination say all that it holds, and a published one's are fields only where they may change",
  async (state) => {
    const said = async (held: Partial<ExaminationInFull>) => {
      const host = await settingsShown(
        ["examinations:write", "content:read", "results:release"],
        { ...DRAFT, ...held, state },
      );
      return `${host.textContent} ${fieldsOf(host).join()}`;
    };
    const seen = [await said({})];
    const unsaid = [];
    for (const held of OTHERWISE) {
      const other = await said(held);
      if (seen.includes(other)) {
        unsaid.push(held);
      }
      seen.push(other);
    }
    expect(unsaid).toEqual([]);
  },
);

/**
 * platform/staff-interface/examinations#Wrong admission seen before the publication
 * platform/staff-interface/examinations#End that waits for every answer
 * platform/staff-interface/examinations#Two teachers' tests of one title
 */
test("before its publication, a draft names each setting that then stays, and what is unusual of the rest", () => {
  const { host, show } = showScreen(
    <FixedByPublication
      examination={{ ...DRAFT, test_title: "SIMAK UI", test_version: 2 }}
      test={SIMAK}
    />,
  );
  const lines = () =>
    [...host.querySelectorAll("li")].map(({ textContent }) => textContent);
  expect(lines()).toEqual([
    `Test: SIMAK UI, version 2 (made by Ani, ${shownTime(SIMAK.created_at, "en")})`,
    "How often each may take it: 1",
    "Who lets candidates in: Their code alone, as they enter it",
    "Candidates see their result: As soon as they end",
    "Candidates see the solutions and explanations: With their result",
    "Who marks each response: One marker",
  ]);
  expect(host.querySelector("a")?.getAttribute("href")).toBe(
    "/examinations/exm_1/settings",
  );

  show(
    <FixedByPublication
      examination={{
        ...DRAFT,
        candidates_read: "score",
        candidates_may_cancel: true,
        score_board: true,
        safe_exam_browser: true,
        start_code_minutes: 15,
        device_check: "sound",
        end_waits_for_answers: true,
        time_warning_minutes: 10,
        marking: { markers: 2, tolerance: 1, resolution: "mean" },
      }}
      test={undefined}
    />,
  );
  // The title of the test is absent where the kernel did not answer with it.
  expect(lines()).toHaveLength(13);
  expect(lines()).toContain(WORDS.endWaitsFixed);
});

/**
 * platform/staff-interface/examinations#Make-up examination after a wrong setting
 * platform/staff-interface/examinations#Another examination in Safe Exam Browser
 */
test("another examination like one has its settings and neither its title, nor its times, nor its Browser Exam Keys, and what a role may not state is as usual", () => {
  const held: ExaminationInFull = {
    ...DRAFT,
    ends_at: "2027-01-11T11:00:00Z",
    attempt_limit: 3,
    score_board: true,
    safe_exam_browser: true,
    browser_exam_keys: ["d4".repeat(32)],
    part_schedule: [
      {
        test_part: "math",
        opens_at: "2027-01-11T08:00:00Z",
        closes_at: "2027-01-11T09:00:00Z",
      },
    ],
    cohort_scores: [
      {
        method: "standardised",
        source: "PU_RAW",
        mean: 500,
        standard_deviation: 100,
        target: "PU_STD",
      },
    ],
  };
  const all = creationOf(
    likenessOf(held, ["content:read", "examinations:write", "results:release"]),
  );
  expect(all).toMatchObject({
    test: "tst_1",
    test_version: 1,
    title: "",
    attempt_limit: 3,
    admitted_by: "automatic",
    results_released: "at_completion",
    solutions_shown: "at_completion",
    score_board: true,
    safe_exam_browser: true,
    cohort_scores: held.cohort_scores,
  });
  for (const own of [
    "opens_at",
    "closes_at",
    "ends_at",
    "part_schedule",
    "browser_exam_keys",
  ]) {
    expect(all).not.toHaveProperty(own);
  }
  expect(
    creationOf(likenessOf(held, ["content:read", "examinations:write"])),
  ).toMatchObject({
    results_released: "at_completion",
    solutions_shown: "at_completion",
  });
  const less = creationOf(likenessOf(held, ["examinations:write"]));
  expect(less).toMatchObject({
    results_released: "by_staff",
    solutions_shown: "at_close",
    score_board: false,
  });
  expect(less).not.toHaveProperty("cohort_scores");
});

/** platform/staff-interface/examinations#Practice test open for months */
test("an examination is open until the end of a last day, which stays as its opening moves", async () => {
  const { host } = showScreen(
    <NewExamination
      onMeChanged={() => undefined}
      scopes={["examinations:write"]}
    />,
  );
  const blank = (index: number) => {
    const blanks = host.querySelectorAll(".staff-sentence .staff-blank");
    const button = blanks[index]?.querySelector("button");
    if (button == null) {
      throw new Error("the sentence has such a blank");
    }
    return button;
  };
  const enter = async (
    at: number,
    field: string,
    date: readonly [day: string, month: string, year: string],
  ) => {
    press(blank(at));
    await drawn();
    const inputs = [...document.querySelectorAll("fieldset")]
      .find((each) => each.querySelector("legend")?.textContent === field)
      ?.querySelectorAll("input");
    if (inputs === undefined) {
      throw new Error(`the blank has the field ${field}`);
    }
    for (const [index, input] of [...inputs].entries()) {
      await userEvent.fill(input, date[index] ?? "");
    }
    // Closed, the popover gives the focus back, and the date counts.
    await userEvent.keyboard("{Escape}");
    await drawn();
  };
  expect(blank(4).textContent).toBe("for 3 hours");
  const year = String(new Date().getFullYear() + 1);
  await enter(4, WORDS.lastDay, ["30", "6", year]);
  const until = blank(4).textContent;
  expect(until).toMatch(/^until \w{3},? .*30.*23:59$/);
  await enter(2, WORDS.anotherDay, ["2", "2", year]);
  expect(blank(4).textContent).toBe(until);
  // No last day before the opening is taken.
  await enter(4, WORDS.lastDay, ["1", "2", year]);
  expect(blank(4).textContent).toBe(until);
});
