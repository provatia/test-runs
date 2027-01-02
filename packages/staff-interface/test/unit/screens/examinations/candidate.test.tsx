import type {
  Entry,
  ExaminationInFull,
  Scope,
} from "@provatia/platform-client";
import { expect, onTestFinished, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ENGLISH as NEEDS_WORDS } from "../../../../src/locales/access-needs/english.ts";
import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { CandidateOfExamination } from "../../../../src/screens/examinations/candidate.tsx";
import { shownAt } from "../../../../src/time/shown.ts";
import { Toasts } from "../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  press,
  refused,
  settle,
  shownButton,
  showScreen,
} from "../../../support.tsx";
import { DRAFT, roomWith } from "./support.ts";

const WORDS = EXAMINATIONS.examinations;

const ENTRIES = "/v1/examinations/exm_1/entries";

/** An administrator's scopes, by which a score from elsewhere is given. */
const ADMINISTRATOR: readonly Scope[] = ["entries:write", "results:write"];

/** What a test of a second stage needs of each candidate. */
const NEEDS: NonNullable<ExaminationInFull["candidate_needs"]> = {
  scores: [
    {
      identifier: "SKD",
      label: "Nilai SKD",
      number_type: "float",
      minimum: 0,
      maximum: 550,
    },
  ],
  parts: [
    { identifier: "PSI", title: "Psikotes tambahan", variable: "CHOSEN_PARTS" },
  ],
};

/** The entry of Ani, who has not come yet. */
const ANI: Entry = {
  id: "Ani",
  candidate_record: "rec_1",
  name: "Ani",
  reference: "P008",
  state: "absent",
  attempt_count: 0,
  attempt_open: false,
  room: null,
  created_at: "2027-01-11T08:00:00Z",
};

/** The context values of one who chose the part. */
const CHOSE = { CHOSEN_PARTS: { list: { identifier: ["PSI"] } } };

/**
 * The screen of `held`, in an examination that says `says` of itself, read by
 * a staff member with `scopes`, and the requests that changed something. Each
 * change is answered by `answer`, or else with the entry as it is held.
 */
function candidateShown(
  held: Partial<Entry> = {},
  {
    says = {},
    scopes = ADMINISTRATOR,
    answer,
  }: {
    readonly says?: Partial<ExaminationInFull>;
    readonly scopes?: readonly Scope[];
    readonly answer?: (
      path: string,
      body: string | undefined,
      headers: Headers,
    ) => unknown;
  } = {},
) {
  const entry: Entry = { ...ANI, ...held };
  const sent: (readonly [path: string, body: unknown])[] = [];
  answerRequests((path, body, headers) => {
    if (body !== undefined) {
      sent.push([path.replace(ENTRIES, ""), JSON.parse(body)]);
    }
    return (
      answer?.(path, body, headers) ??
      (path.startsWith("/v1/tests/")
        ? {
            timed_units: [
              { identifier: "P1", title: "Moons", maximum_seconds: 3600 },
            ],
          }
        : path.startsWith(ENTRIES)
          ? Response.json(entry, { headers: { ETag: '"1"' } })
          : { ...DRAFT, entries: 1, candidate_needs: NEEDS, ...says })
    );
  });
  window.history.replaceState(null, "", "/examinations/exm_1/candidates/Ani");
  onTestFinished(() => window.history.replaceState(null, "", "/"));
  const { host } = showScreen(
    <Toasts>
      <CandidateOfExamination id="exm_1" entry="Ani" scopes={scopes} />
    </Toasts>,
  );
  return { host, sent };
}

/** The labels of the fields of `host`. */
function fieldsOf(host: HTMLElement): readonly string[] {
  return [...host.querySelectorAll("input")].map(
    (field) => field.labels?.[0]?.textContent ?? "",
  );
}

/** platform/staff-interface/examinations#Score, part, and room of one candidate */
test("the score, the parts, and the room of a candidate are saved with one press, and each alone where only it changed", async () => {
  const { host, sent } = candidateShown();
  const save = await shownButton(host, ENGLISH.save);
  await page.getByLabelText("Nilai SKD").fill("412,5");
  await page.getByLabelText("Psikotes tambahan").click();
  await page.getByLabelText(WORDS.room).fill(" Sabtu pagi ");
  press(save);
  await expect
    .poll(() => sent)
    .toEqual([
      ["/Ani", { room: "Sabtu pagi", context_values: CHOSE }],
      ["/Ani/outcomes/SKD", { value: 412.5 }],
    ]);

  // What was entered is held as nobody saved it: another press sends it again.
  await page.getByLabelText("Psikotes tambahan").click();
  await page.getByLabelText(WORDS.room).fill("");
  settle();
  press(save);
  await expect
    .poll(() => sent.slice(2))
    .toEqual([["/Ani/outcomes/SKD", { value: 412.5 }]]);
});

/** Two scores that a test needs from elsewhere. */
const TWO_SCORES: Partial<ExaminationInFull> = {
  candidate_needs: {
    scores: ["SKD", "SKB"].map((identifier) => ({
      identifier,
      number_type: "integer",
    })),
    parts: [],
  },
};

/**
 * The screen of Ani, whose entry holds the scores `outcomes`, on a platform
 * that refuses one given on what the entry no longer holds. `change` gives
 * scores as a colleague does, and `onGiven` learns of each that is taken.
 */
function scoresShown(
  outcomes: Record<string, number>,
  says: Partial<ExaminationInFull> = {},
  onGiven: () => void = () => undefined,
) {
  let held = outcomes;
  const change = (given: Record<string, number>) => {
    held = { ...held, ...given };
  };
  const { host } = candidateShown(
    {},
    {
      says,
      answer: (path, body, headers) => {
        const [entry, outcome] = path.split("/outcomes/");
        if (entry !== `${ENTRIES}/Ani`) {
          return undefined;
        }
        const tag = `"${Object.values(held).join()}"`;
        if (outcome === undefined || body === undefined) {
          const read = { ...ANI, outcomes: held };
          return Response.json(read, { headers: { ETag: tag } });
        }
        if (headers.get("if-match") !== tag) {
          return refused(412, "precondition_failed");
        }
        const { value } = JSON.parse(body) as { readonly value: number };
        change({ [outcome]: value });
        const answer = { ...ANI, outcomes: held };
        onGiven();
        return answer;
      },
    },
  );
  return { host, change, held: () => held };
}

/** platform/staff-interface/actions#Score from elsewhere changed by two people */
test("a score entered over the one a colleague gave stays in its field, which says what theirs is, and is given at the next press", async () => {
  const { host, change, held } = scoresShown({ SKD: 350 });
  const save = await shownButton(host, ENGLISH.save);
  const score = page.getByLabelText("Nilai SKD");
  await score.fill("355");
  change({ SKD: 450 });
  press(save);
  await expect.element(score).toHaveAttribute("aria-invalid", "true");
  expect(host.textContent).toContain(ENGLISH.changedMeanwhile("450"));
  expect(host.textContent).toContain(ENGLISH.problems.precondition_failed);
  await expect.element(score).toHaveValue("355");
  expect(held()).toEqual({ SKD: 450 });

  settle();
  press(save);
  await expect.poll(held).toEqual({ SKD: 355 });
  await expect.element(score).not.toHaveAttribute("aria-invalid");
});

test("two scores of a candidate are given with one press, each on what the one before left", async () => {
  const { host, held } = scoresShown({ SKD: 350, SKB: 60 }, TWO_SCORES);
  const save = await shownButton(host, ENGLISH.save);
  await page.getByLabelText("SKD").fill("355");
  await page.getByLabelText("SKB").fill("61");
  press(save);
  await expect.poll(held).toEqual({ SKD: 355, SKB: 61 });
  await expect
    .poll(() => host.textContent)
    .toContain(WORDS.contextSaved("Ani"));
});

test("a score that a colleague gives between two of one press is not replaced unseen", async () => {
  const { host, change, held } = scoresShown(
    { SKD: 350, SKB: 60 },
    TWO_SCORES,
    () => change({ SKB: 80 }),
  );
  const save = await shownButton(host, ENGLISH.save);
  await page.getByLabelText("SKD").fill("355");
  const second = page.getByLabelText("SKB");
  await second.fill("61");
  press(save);
  await expect.element(second).toHaveAttribute("aria-invalid", "true");
  expect(host.textContent).toContain(ENGLISH.changedMeanwhile("80"));
  expect(held()).toEqual({ SKD: 355, SKB: 80 });
  expect(host.textContent).not.toContain(WORDS.contextSaved("Ani"));
});

/** platform/staff-interface/examinations#Room of a candidate */
test("the room of a candidate is one of those of the examination, offered with their hours, or another that is typed", async () => {
  const at = (hour: number, minute = 0) =>
    new Date(2027, 0, 11, hour, minute).toISOString();
  const { host, sent } = candidateShown(
    { room: "Bandung 1" },
    {
      says: {
        opens_at: at(8),
        closes_at: at(8, 30),
        rooms: [
          roomWith("Bandung 1", 180),
          roomWith("Bandung 2", 0, { opens_at: at(13), closes_at: at(13, 30) }),
        ],
      },
    },
  );
  const save = await shownButton(host, ENGLISH.save);
  const room = page.getByRole("combobox", { name: WORDS.room });
  await expect.element(room).toHaveDisplayValue("Bandung 1: 08:00 – 08:30");
  expect([...host.querySelectorAll("option")].map(({ text }) => text)).toEqual([
    WORDS.noRoom,
    "Bandung 1: 08:00 – 08:30",
    "Bandung 2: 13:00 – 13:30",
    WORDS.otherRoom,
  ]);
  await room.selectOptions(WORDS.otherRoom);
  press(save);
  const other = page.getByRole("textbox", { name: WORDS.otherRoom });
  await expect.element(other).toHaveAttribute("aria-invalid", "true");
  expect(host.textContent).toContain(WORDS.otherRoomRule);
  expect(sent).toEqual([]);

  await room.selectOptions("Bandung 2: 13:00 – 13:30");
  press(save);
  await expect.poll(() => sent).toEqual([["/Ani", { room: "Bandung 2" }]]);
});

/** platform/staff-interface/examinations#Score beyond its range */
test.for(["4000", "-1", "abc", ""])(
  "the score %j is refused beside its field, and nothing is saved",
  async (text) => {
    const { host, sent } = candidateShown({ outcomes: { SKD: 350 } });
    const save = await shownButton(host, ENGLISH.save);
    const score = page.getByLabelText("Nilai SKD");
    await expect.element(score).toHaveValue("350");
    await score.fill(text);
    await page.getByLabelText(WORDS.room).fill("Lab 2");
    press(save);
    await expect.element(score).toHaveAttribute("aria-invalid", "true");
    expect(host.textContent).toContain(
      EXAMINATIONS.results.engine.rule(false, "0", "550"),
    );
    expect(sent).toEqual([]);
  },
);

/** platform/staff-interface/examinations#Candidate without a score from elsewhere */
test("a candidate goes without a score that the test needs, or has one after all", async () => {
  const without = () =>
    page.getByRole("checkbox", { name: WORDS.noScoreOf("Nilai SKD") });
  const score = () => page.getByRole("textbox", { name: "Nilai SKD" });
  const none = candidateShown({ outcomes: { SKD: 350 } });
  const save = await shownButton(none.host, ENGLISH.save);
  await expect.element(without()).not.toBeChecked();
  await without().click();
  await expect.element(score()).toHaveValue("");
  press(save);
  await expect
    .poll(() => none.sent)
    .toEqual([["/Ani/outcomes/SKD", { value: null }]]);
  document.body.replaceChildren();

  const after = candidateShown({ outcomes: { SKD: null } });
  const again = await shownButton(after.host, ENGLISH.save);
  await expect.element(without()).toBeChecked();
  await score().fill("412");
  await expect.element(without()).not.toBeChecked();
  press(again);
  await expect
    .poll(() => after.sent)
    .toEqual([["/Ani/outcomes/SKD", { value: 412 }]]);
});

/** platform/staff-interface/actions#Candidate of an examination closed meanwhile */
test("the room entered for a candidate stays, and why it was not saved, once a colleague has closed the examination", async () => {
  let readings = 0;
  const { host, sent } = candidateShown(
    {},
    {
      answer: (path, body) => {
        if (body !== undefined) {
          return refused(409, "examination_closed");
        }
        if (path !== `${ENTRIES}/Ani`) {
          return undefined;
        }
        readings += 1;
        return Response.json(
          { ...ANI, room: readings === 1 ? null : "Lab 1" },
          { headers: { ETag: `"${String(readings)}"` } },
        );
      },
    },
  );
  const save = await shownButton(host, ENGLISH.save);
  const room = page.getByLabelText(WORDS.room);
  await room.fill("Lab 2");
  press(save);
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(ENGLISH.problems.examination_closed);
  expect(readings).toBeGreaterThan(1);
  await expect.element(room).toHaveValue("Lab 2");
  expect(sent).toEqual([["/Ani", { room: "Lab 2" }]]);
});

test("a score that may reach a thousand is refused with 3 decimals, and its field says how to write one", async () => {
  const { host, sent } = candidateShown(
    { outcomes: { SKD: 350 } },
    {
      says: {
        candidate_needs: {
          scores: [{ identifier: "SKD", number_type: "float" }],
          parts: [],
        },
      },
    },
  );
  const save = await shownButton(host, ENGLISH.save);
  const score = page.getByLabelText("SKD");
  await score.fill("27,855");
  press(save);
  await expect.element(score).toHaveAttribute("aria-invalid", "true");
  expect(host.querySelector(".provatia-field-error")?.textContent).toContain(
    WORDS.thousandsRule(false),
  );
  expect(sent).toEqual([]);
});

/** platform/staff-interface/examinations#Test that needs nothing of its candidates */
test("a test that needs nothing of its candidates is asked nothing beside the room and the time of their own", async () => {
  const { host } = candidateShown(
    {},
    { says: { candidate_needs: { scores: [], parts: [] } } },
  );
  await shownButton(host, ENGLISH.save);
  expect(fieldsOf(host)).toEqual([WORDS.room]);
  expect(host.querySelector("summary")?.textContent).toContain(
    WORDS.additionalTime,
  );
});

/** platform/staff-interface/examinations#Score read by an invigilator */
test("an invigilator reads the score, and once the attempt has started the parts and the time too", async () => {
  const { host } = candidateShown(
    {
      attempt_count: 1,
      context_values: CHOSE,
      additional_seconds: { P1: 450 },
    },
    { scopes: ["entries:write"], says: { state: "published" } },
  );
  await shownButton(host, ENGLISH.save);
  expect(fieldsOf(host)).toEqual([WORDS.room]);
  const said = host.textContent;
  expect(said).toContain(`Nilai SKD: ${WORDS.noScoreYet}`);
  expect(said).toContain(`${WORDS.chosenParts}: Psikotes tambahan`);
  /** platform/staff-interface/examinations#Own time once the attempt has started */
  await expect.poll(() => host.textContent).toContain("Moons: 7:30");
});

/** platform/staff-interface/examinations#Score put right after the release */
test("a score that replaces another of a released result is asked for its reason, and a first one is not", async () => {
  const released = {
    released_at: "2027-01-12T02:00:00Z",
    attempt_count: 1,
    outcomes: { SKD: 350 },
  };
  const { host, sent } = candidateShown(released, {
    says: { state: "closed" },
  });
  const save = await shownButton(host, ENGLISH.save);
  expect(fieldsOf(host)).toEqual(["Nilai SKD", WORDS.noScoreOf("Nilai SKD")]);
  await page.getByLabelText("Nilai SKD").fill("450");
  press(save);
  const reason = page.getByLabelText(WORDS.scoreReason);
  await expect.element(reason).toHaveAttribute("aria-invalid", "true");
  expect(sent).toEqual([]);
  await reason.fill("Read wrong from the letter");
  settle();
  press(save);
  await expect
    .poll(() => sent)
    .toEqual([
      [
        "/Ani/outcomes/SKD",
        { value: 450, reason: "Read wrong from the letter" },
      ],
    ]);
});

/** platform/staff-interface/examinations#Candidate while the kernel is out of reach */
test("what the test needs is read again where it could not be read", async () => {
  let isAway = true;
  const { host } = candidateShown(
    {},
    {
      answer: (path) =>
        isAway && path === "/v1/examinations/exm_1" ? DRAFT : undefined,
    },
  );
  const again = await shownButton(host, ENGLISH.retry);
  expect(host.textContent).toContain(WORDS.needsUnread);
  isAway = false;
  press(again);
  await shownButton(host, ENGLISH.save);
  expect(fieldsOf(host)).toContain("Nilai SKD");
});

/** platform/staff-interface/examinations#Seven and a half minutes more for one candidate */
test("a candidate is given time of their own for what has a time limit, which is sent alone", async () => {
  const { host, sent } = candidateShown();
  const save = await shownButton(host, ENGLISH.save);
  await userEvent.click(host.querySelector("summary") ?? host);
  await page.getByLabelText(WORDS.additionalTimeOf("Moons")).fill("7:30");
  press(save);
  await expect
    .poll(() => sent)
    .toEqual([["/Ani", { additional_seconds: { P1: 450 } }]]);
});

/** platform/staff-interface/accessibility#Seven and a half minutes typed on a telephone */
test("a field whose value may hold a colon or a minus calls up every key", async () => {
  const from = (identifier: string, minimum?: number) => ({
    identifier,
    number_type: "float" as const,
    ...(minimum === undefined ? {} : { minimum }),
  });
  const { host } = candidateShown(
    {},
    {
      says: {
        candidate_needs: {
          scores: [from("SKD", 0), from("ABILITY", -4), from("ANY")],
          parts: [],
        },
      },
    },
  );
  await shownButton(host, ENGLISH.save);
  await userEvent.click(host.querySelector("summary") ?? host);
  const keysOf = (label: string) =>
    (page.getByLabelText(label).element() as HTMLInputElement).inputMode;
  await expect
    .element(page.getByLabelText(WORDS.additionalTimeOf("Moons")))
    .toBeVisible();
  expect(["SKD", "ABILITY", "ANY"].map(keysOf)).toEqual([
    "decimal",
    "text",
    "text",
  ]);
  expect(keysOf(WORDS.additionalTimeOf("Moons"))).toBe("");
});

test("the time of one part is taken back with null, and that of another left out", async () => {
  const { host, sent } = candidateShown({
    additional_seconds: { P1: 450, P2: 300 },
  });
  const save = await shownButton(host, ENGLISH.save);
  await userEvent.click(host.querySelector("summary") ?? host);
  await page.getByLabelText(WORDS.additionalTimeOf("Moons")).fill("");
  press(save);
  await expect
    .poll(() => sent)
    .toEqual([["/Ani", { additional_seconds: { P1: null } }]]);
});

/** platform/staff-interface/examinations#Time of their own beside access needs */
test.for([{ P1: 600 }, {}])(
  "the time that the access needs give is said beside a time of their own of %o",
  async (additional_seconds) => {
    const { host } = candidateShown(
      { additional_seconds },
      {
        scopes: ["entries:write", "candidates:read"],
        answer: (path) =>
          path === "/v1/candidate-records/rec_1"
            ? {
                access_needs: {
                  more_time: { kind: "multiplier", multiplier: 1.5 },
                },
              }
            : undefined,
      },
    );
    await expect
      .poll(() => host.textContent)
      .toContain(WORDS.timeOfNeeds(NEEDS_WORDS.phrases.half));
  },
);

/** platform/staff-interface/examinations#Time of their own that the end cuts short */
test("a time of their own that the end may cut short is said once it is saved, until the attempt starts", async () => {
  const end = "2027-01-11T11:00:00Z";
  const said = WORDS.endsBefore(shownAt(end, "en"));
  let given = false;
  const shown = (held: Partial<Entry>) =>
    candidateShown(held, {
      says: { state: "published", ends_at: end },
      scopes: ["entries:write", "candidates:read"],
      answer: (path, body) => {
        given ||= body !== undefined;
        return path.startsWith("/v1/candidate-records/rec_1/additional-times")
          ? {
              data: given
                ? [
                    { entry: "Budi", cut_short_at: "2027-01-12T11:00:00Z" },
                    { entry: "Ani", cut_short_at: end },
                  ]
                : [],
            }
          : path === "/v1/candidate-records/rec_1"
            ? { access_needs: {} }
            : undefined;
      },
    }).host;
  const host = shown({});
  const save = await shownButton(host, ENGLISH.save);
  expect(host.textContent).not.toContain(said);
  await userEvent.click(host.querySelector("summary") ?? host);
  await page.getByLabelText(WORDS.additionalTimeOf("Moons")).fill("30");
  press(save);
  await expect.poll(() => host.textContent).toContain(said);

  const started = shown({
    state: "admitted",
    attempt_count: 1,
    attempt_open: true,
    additional_seconds: { P1: 1800 },
  });
  await expect.poll(() => started.textContent).toContain("Moons");
  expect(started.textContent).not.toContain(said);
});

/** platform/staff-interface/examinations#One time limit for the whole test */
test.for([
  [
    [{ identifier: "skd", title: "SKD CPNS", maximum_seconds: 6000 }],
    [WORDS.additionalTimeOf("SKD CPNS")],
  ],
  [[], []],
] as const)(
  "the time of their own is asked for %j alone",
  async ([units, labels]) => {
    const { host } = candidateShown(
      {},
      {
        answer: (path) =>
          path.startsWith("/v1/tests/") ? { timed_units: units } : undefined,
      },
    );
    await shownButton(host, ENGLISH.save);
    await userEvent.click(host.querySelector("summary") ?? host);
    const details = () => host.querySelector("details");
    await expect
      .poll(() =>
        [...(details()?.querySelectorAll("label") ?? [])].map(
          (label) => label.textContent,
        ),
      )
      .toEqual(labels);
    await expect
      .poll(() => details()?.textContent.includes(WORDS.noTimeLimit))
      .toBe(units.length === 0);
  },
);

/** platform/staff-interface/examinations#Candidate refused at the door */
test("a candidate is withdrawn unless they wait or their attempt is open, and reinstated with what they finished until the examination is closed", async () => {
  const offered = async (
    held: Partial<Entry>,
    state: ExaminationInFull["state"] = "published",
  ) => {
    const { host } = candidateShown(held, { says: { state } });
    await expect.poll(() => host.querySelector("h1")?.textContent).toBe("Ani");
    await expect.poll(() => host.textContent).toContain("Nilai SKD");
    return [WORDS.leave, WORDS.reinstate].filter((label) =>
      [...host.querySelectorAll("button")].some(
        ({ textContent }) => textContent === label,
      ),
    );
  };
  expect(await offered({})).toEqual([WORDS.leave]);
  expect(await offered({ state: "waiting" })).toEqual([]);
  expect(await offered({ state: "refused" })).toEqual([WORDS.leave]);
  expect(await offered({ state: "completed", attempt_count: 1 })).toEqual([
    WORDS.leave,
  ]);
  /** platform/entries#Entry admitted before its start */
  expect(await offered({ state: "admitted" })).toEqual([WORDS.leave]);
  expect(
    await offered({ state: "admitted", attempt_count: 1, attempt_open: true }),
  ).toEqual([]);
  expect(await offered({}, "closed")).toEqual([]);
});

/** platform/staff-interface/actions#Candidate taken off a draft by mistake */
test("a candidate removed from a draft by mistake comes back with their own room, time, parts, and scores", async () => {
  const { host, sent } = candidateShown(
    {
      room: "Lab 2",
      additional_seconds: { test: 1800 },
      context_values: CHOSE,
      outcomes: { SKD: 412 },
    },
    {
      answer: (path) =>
        path === ENTRIES ? { added: [{ ...ANI, id: "again" }] } : undefined,
    },
  );
  press(await shownButton(host, WORDS.leave));
  const back = await shownButton(host, WORDS.reinstate);
  settle();
  press(back);
  await expect
    .poll(() => sent)
    .toEqual([
      ["", { candidate_records: ["rec_1"], room: "Lab 2" }],
      ["/again", { context_values: CHOSE, additional_seconds: { test: 1800 } }],
      ["/again/outcomes/SKD", { value: 412 }],
    ]);
  await expect
    .poll(() => window.location.pathname)
    .toBe("/examinations/exm_1/candidates/again");
  expect(() => buttonOf(host, WORDS.leave)).toThrow();
});

/** platform/staff-interface/actions#Candidate taken off a draft by mistake */
test.for([
  ["parts and time", "/again"],
  ["score", "/again/outcomes/SKD"],
] as const)(
  "a candidate who comes back to a draft, but whose %s are refused, is said to lack something",
  async ([, refusing]) => {
    const { host } = candidateShown(
      { additional_seconds: { test: 1800 }, outcomes: { SKD: 412 } },
      {
        answer: (path, body) =>
          path === ENTRIES
            ? { added: [{ ...ANI, id: "again" }] }
            : path === `${ENTRIES}${refusing}` && body !== undefined
              ? refused(422, "invalid_request")
              : undefined,
      },
    );
    press(await shownButton(host, WORDS.leave));
    const back = await shownButton(host, WORDS.reinstate);
    settle();
    press(back);
    await expect
      .poll(() => window.location.pathname)
      .toBe("/examinations/exm_1/candidates/again");
    await expect
      .poll(() => host.textContent)
      .toContain(WORDS.enteredWithoutAll("Ani"));
  },
);

/** platform/staff-interface/actions#Candidate given a score before they are taken out */
test("a candidate to whom a colleague gave a score since stays in the draft, and is shown with it", async () => {
  const entry = { held: ANI, tag: '"1"' };
  const { host } = candidateShown(
    {},
    {
      answer: (path, _, headers) =>
        path !== `${ENTRIES}/Ani`
          ? undefined
          : (headers.get("if-match") ?? entry.tag) === entry.tag
            ? Response.json(entry.held, { headers: { ETag: entry.tag } })
            : refused(412, "precondition_failed"),
    },
  );
  const leave = await shownButton(host, WORDS.leave);
  Object.assign(entry, {
    held: { ...ANI, outcomes: { SKD: 412 } },
    tag: '"2"',
  });
  press(leave);

  await expect
    .poll(() => host.textContent)
    .toContain(WORDS.changedBeforeRemoval);
  const values = [...host.querySelectorAll("input")].map(({ value }) => value);
  expect(values).toContain("412");
  expect(host.textContent).not.toContain(WORDS.reinstate);
});

test("a candidate taken off a draft whom a colleague has entered since is said to be entered, in the list", async () => {
  const { host } = candidateShown(
    {},
    { answer: (path) => (path === ENTRIES ? { added: [] } : undefined) },
  );
  press(await shownButton(host, WORDS.leave));
  const back = await shownButton(host, WORDS.reinstate);
  settle();
  press(back);
  await expect
    .poll(() => window.location.pathname)
    .toBe("/examinations/exm_1/candidates");
  await expect.poll(() => host.textContent).toContain(WORDS.entered(0));
});
