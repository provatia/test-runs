import type {
  ResultOfOneAttempt,
  TakenResponse,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { MarkForm } from "../../../../src/screens/examinations/marking/mark-form.tsx";
import { CorrectionScreen } from "../../../../src/screens/examinations/results/correction.tsx";
import { AwaitedScores } from "../../../../src/screens/examinations/results/engine-outcomes.tsx";
import {
  answerRequests,
  drawn,
  heldAnswer,
  press,
  refused,
  settle,
  showScreen,
} from "../../../support.tsx";

const TAKEN = {
  id: "rsp_1",
  title: "Essay",
  outcomes: [
    { identifier: "SCORE", base_type: "float", minimum: 0, maximum: 1000 },
  ],
} as unknown as TakenResponse;

/** The form that records a mark. */
const MARK_FORM = (
  <MarkForm
    taken={TAKEN}
    read={{ tag: undefined, renew: () => Promise.resolve() }}
    onRecorded={() => undefined}
    onKept={() => undefined}
  />
);

const MARKS = {
  response: "rsp_1",
  state: "settled",
  marks: [],
  corrections: [],
};

/** A result with a score from outside the test that has the range `range`. */
function resultWith(range: object, released?: string) {
  return {
    attempt: "att_1",
    status: "final",
    released_at: released,
    name: "Budi Santoso",
    items: [{ key: "q1", number: 1, response: "rsp_1", outcomes: [] }],
    engine_outcomes: [
      { identifier: "SCORE", number_type: "float", awaited: true, ...range },
    ],
    revisions: [],
  } as unknown as ResultOfOneAttempt;
}

/** What a busy platform answers. */
const BUSY = [
  { status: 503, code: "temporarily_unavailable", title: "", detail: "busy" },
  {
    status: 503,
    headers: { "Content-Type": "application/problem+json" },
  },
] as const;

/**
 * `screen`, once `typed` was entered in its field `name` and sent with the
 * Enter key; the answer is held.
 */
async function sending(screen: ReactNode, name: string, typed: string) {
  const bodies: unknown[] = [];
  const held = heldAnswer();
  answerRequests((path, body) => {
    if (body !== undefined) {
      bodies.push(JSON.parse(body));
      return held.answer;
    }
    return path.endsWith("/marks")
      ? MARKS
      : path.includes("/items/")
        ? { key: "q1", title: "Essay", outcomes: [], stimuli: [], markup: "" }
        : path.endsWith("/result")
          ? resultWith({})
          : { data: [] };
  });
  const { host } = showScreen(screen);
  const find = () => host.querySelector<HTMLInputElement>(`[name="${name}"]`);
  await expect.poll(find).not.toBeNull();
  const field = find();
  if (field === null) {
    throw new Error(`no field is named ${name}`);
  }
  await userEvent.fill(field, typed);
  await userEvent.keyboard("{Enter}");
  await expect.poll(() => bodies.length).toBe(1);
  return { host, field, bodies, held };
}

/** The value that {@link sending} sends, which is not saved. */
async function sentFrom(
  ...given: Parameters<typeof sending>
): Promise<unknown> {
  const { bodies, held } = await sending(...given);
  await held.give(...BUSY);
  await drawn();
  return bodies[0];
}

/**
 * The form that gives a score from outside the test that has the range
 * `range`, of a result released at `released`, if it was.
 */
function engineForm(range: object, released?: string): ReactNode {
  return (
    <AwaitedScores
      result={resultWith(range, released)}
      read={{ tag: '"1"', renew: () => Promise.resolve() }}
      needed={[]}
      scopes={["results:write"]}
      onGiven={() => undefined}
    />
  );
}

/** platform/staff-interface/accessibility#Mark of a thousand */
test("a mark, a correction, and a score for a CAT engine that may be thousands are sent as typed, for the API to refuse", async () => {
  expect(await sentFrom(MARK_FORM, "SCORE", "1.000")).toEqual({
    values: { SCORE: "1.000" },
  });
  expect(
    await sentFrom(
      <CorrectionScreen examination="exm_1" attempt="att_1" response="rsp_1" />,
      "value",
      "1.000",
    ),
  ).toMatchObject({ value: "1.000" });
  expect(
    await sentFrom(engineForm({ maximum: 1600 }), "SCORE", "1.200"),
  ).toEqual({ value: "1.200" });
});

test("a score from outside the test that changes a released result is sent with its reason, which the API asks for", async () => {
  const { host, bodies, held } = await sending(
    engineForm({ maximum: 4 }, "2027-02-03T08:00:00Z"),
    "SCORE",
    "3",
  );

  const reason = host.querySelector("textarea");
  expect(bodies).toEqual([{ value: 3, reason: "" }]);
  const refusal = {
    status: 422,
    code: "invalid_request",
    title: "",
    detail: "",
    errors: [{ field: "/reason", detail: "is empty" }],
  };
  await held.give(refusal, {
    status: 422,
    headers: { "Content-Type": "application/problem+json" },
  });
  const said = () =>
    reason
      ?.getAttribute("aria-describedby")
      ?.split(" ")
      .map((id) => document.getElementById(id)?.textContent);
  await expect
    .poll(said)
    .toContain(EXAMINATIONS.results.correctionRules["/reason"]);
});

/** platform/staff-interface/results#Mark from which the question computes its score */
test.each([
  { given: { SCORE: 6 }, shown: "Score: 6" },
  { given: { BAND: 6 }, shown: "BAND 6" },
  { given: { LANGUAGE: 6, CONTENT: 5 }, shown: "Language 6" },
])(
  "a mark of $given is corrected beside what it gave, $shown",
  async ({ given, shown }) => {
    const outcomes = Object.entries({ SCORE: 12, ...given }).map(
      ([identifier, float]) => ({
        identifier,
        value: { base: { float } },
        ...(identifier === "LANGUAGE" ? { label: "Language" } : {}),
      }),
    );
    const ranges = Object.fromEntries(
      Object.keys(given).map((outcome) => [
        outcome,
        { minimum: 0, maximum: 9 },
      ]),
    );
    answerRequests((path) =>
      path.endsWith("/marks")
        ? {
            ...MARKS,
            marks: [
              {
                id: "mrk_1",
                marked_by: "stf_1",
                values: given,
                ranges,
                marked_at: "2027-02-01T09:00:00Z",
              },
            ],
          }
        : path.includes("/items/")
          ? { key: "q1", title: "Essay", outcomes, stimuli: [], markup: "" }
          : path.endsWith("/result")
            ? resultWith({})
            : { data: [] },
    );
    const { host } = showScreen(
      <CorrectionScreen examination="exm_1" attempt="att_1" response="rsp_1" />,
    );
    await expect.poll(() => host.textContent).toContain(shown);
    expect(host.textContent).not.toContain("12");
    expect(host.textContent).not.toContain("LANGUAGE");
  },
);

/** platform/staff-interface/accessibility#Ability with 3 decimals */
test("an ability whose range holds no thousand keeps its decimals", async () => {
  expect(
    await sentFrom(engineForm({ minimum: -4, maximum: 4 }), "SCORE", "-1,234"),
  ).toEqual({ value: -1.234 });
});

test("a corrected score, and one from outside the test that may be below 0, are fields of a number that call up every key", async () => {
  const keysOf = async (...given: Parameters<typeof sending>) => {
    const { field, held } = await sending(...given);
    await held.give(...BUSY);
    await drawn();
    return field.inputMode;
  };
  const correction = (
    <CorrectionScreen examination="exm_1" attempt="att_1" response="rsp_1" />
  );
  expect(await keysOf(correction, "value", "-1")).toBe("text");
  const ability = engineForm({ minimum: -4, maximum: 4 });
  expect(await keysOf(ability, "SCORE", "-1")).toBe("text");
  const scaled = engineForm({ minimum: 0, maximum: 550 });
  expect(await keysOf(scaled, "SCORE", "1")).toBe("decimal");
});

/** platform/staff-interface/actions#Mark recorded over a slow connection */
test.for([
  ["mark", MARK_FORM, "SCORE"],
  [
    "correction",
    <CorrectionScreen examination="exm_1" attempt="att_1" response="rsp_1" />,
    "value",
  ],
  ["score for a CAT engine", engineForm({ maximum: 4 }), "SCORE"],
] as const)(
  "a %s takes no entry while it is saved, and gives the focus to its button where it is not",
  async ([, screen, name]) => {
    const { host, field, bodies, held } = await sending(screen, name, "3");
    await drawn();
    const submit = host.querySelector<HTMLElement>("[type=submit]");
    expect(field.closest("[inert]")).not.toBeNull();
    await userEvent.keyboard("7");
    await held.give(...BUSY);
    await drawn();
    expect(field.closest("[inert]")).toBeNull();
    expect(field.value).toBe("3");
    expect(document.activeElement).toBe(submit);
    expect(bodies).toHaveLength(1);
  },
);

/** The button of `host` that gives what its form holds. */
function submitOf(host: HTMLElement): HTMLElement {
  const submit = host.querySelector<HTMLElement>("[type=submit]");
  if (submit === null) {
    throw new Error("the form has no button");
  }
  return submit;
}

/** platform/staff-interface/results#Score corrected by two people */
test("a correction made after a colleague's says who made theirs, to what, and why, and is made at the next press", async () => {
  const ranges = { SCORE: { minimum: 0, maximum: 5 } };
  const corrections = [
    {
      id: "cor_1",
      outcome: "SCORE",
      value: 2,
      ranges,
      reason: "Added up again",
      corrected_by: "stf_dewi",
      corrected_at: "2027-02-02T08:00:00Z",
    },
  ];
  const correct = (value: number, reason: string, by: string) => {
    const id = `cor_${String(corrections.length + 1)}`;
    const at = "2027-02-03T08:00:00Z";
    corrections.push({
      ...{ id, outcome: "SCORE", value, ranges, reason },
      ...{ corrected_by: by, corrected_at: at },
    });
  };
  answerRequests((path, body, headers) => {
    const tag = `"${String(corrections.length)}"`;
    if (body !== undefined) {
      if (headers.get("if-match") !== tag) {
        return refused(412, "precondition_failed");
      }
      const { value, reason } = JSON.parse(body) as {
        readonly value: number;
        readonly reason: string;
      };
      correct(value, reason, "stf_ani");
      return corrections.at(-1);
    }
    return path.endsWith("/marks")
      ? Response.json(
          {
            ...MARKS,
            marks: [
              {
                id: "mrk_1",
                marked_by: "stf_budi",
                values: { SCORE: 3 },
                ranges,
                marked_at: "2027-02-01T09:00:00Z",
              },
            ],
            corrections,
          },
          { headers: { ETag: tag } },
        )
      : path.includes("/items/")
        ? {
            key: "q1",
            title: "Essay",
            outcomes: [
              {
                identifier: "SCORE",
                value: { base: { float: corrections.at(-1)?.value } },
              },
            ],
            stimuli: [],
            markup: "",
          }
        : path.endsWith("/result")
          ? resultWith({})
          : { data: [] };
  });
  const { host } = showScreen(
    <CorrectionScreen examination="exm_1" attempt="att_1" response="rsp_1" />,
  );
  const field = () => host.querySelector<HTMLInputElement>("[name=value]");
  await expect.poll(field).not.toBeNull();
  await userEvent.fill(field() ?? host, "5");
  await userEvent.fill(host.querySelector("textarea") ?? host, "Read again");
  correct(4, "Appeal 2027-014 upheld", "stf_citra");
  press(submitOf(host));

  const { changedFirst } = EXAMINATIONS.results;
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(
      changedFirst(ENGLISH.actors.colleague, "4", "Appeal 2027-014 upheld"),
    );
  expect(host.textContent).toContain("Score: 4");
  expect(field()?.value).toBe("5");
  expect(corrections).toHaveLength(2);

  settle();
  press(submitOf(host));
  await expect
    .poll(() => corrections.at(-1))
    .toMatchObject({ value: 5, reason: "Read again" });
});

/** platform/staff-interface/results#Ability given by two people */
test("a score that a colleague gave first keeps its form, which says what theirs is, and is given at the next press", async () => {
  const given: number[] = [];
  answerRequests((_, body, headers) => {
    if (body === undefined) {
      return { data: [] };
    }
    if (headers.get("if-match") !== `"${String(given.length)}"`) {
      return refused(412, "precondition_failed");
    }
    given.push((JSON.parse(body) as { readonly value: number }).value);
    return {};
  });
  /** The result as the screen last read it. */
  function Awaited(): ReactNode {
    const [count, setCount] = useState(0);
    const renew = () => {
      setCount(given.length);
      return Promise.resolve();
    };
    const result = resultWith({ maximum: 4, awaited: count === 0 });
    const revisions = given.slice(0, count).map((float, place) => ({
      number: place + 1,
      kind: "outcome_given",
      revised_at: "2027-02-03T08:00:00Z",
      given: [{ identifier: "SCORE", after: { base: { float } } }],
      changed: [],
      annulled: [],
      rescorings: [],
      given_by: "stf_citra",
    }));
    return (
      <AwaitedScores
        result={{ ...result, revisions } as ResultOfOneAttempt}
        read={{ tag: `"${String(count)}"`, renew }}
        needed={[]}
        scopes={["results:write"]}
        onGiven={() => void renew()}
      />
    );
  }
  const { host } = showScreen(<Awaited />);
  const field = () => host.querySelector<HTMLInputElement>("[name=SCORE]");
  await userEvent.fill(field() ?? host, "0.9");
  given.push(0.7);
  press(submitOf(host));

  const { changedFirst } = EXAMINATIONS.results;
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(changedFirst(ENGLISH.actors.colleague, "0.7"));
  expect(field()?.value).toBe("0.9");
  expect(given).toEqual([0.7]);

  settle();
  press(submitOf(host));
  await expect.poll(() => given).toEqual([0.7, 0.9]);
  await expect.poll(field).toBeNull();
});
