import type {
  ResultOfOneAttempt,
  TakenResponse,
} from "@provatia/platform-client";
import type { ReactNode } from "react";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { MarkForm } from "../../../../src/screens/examinations/marking/mark-form.tsx";
import { CorrectionScreen } from "../../../../src/screens/examinations/results/correction.tsx";
import { AwaitedScores } from "../../../../src/screens/examinations/results/engine-outcomes.tsx";
import {
  answerRequests,
  drawn,
  heldAnswer,
  showScreen,
} from "../../../support.tsx";

const TAKEN = {
  id: "rsp_1",
  title: "Essay",
  outcomes: [
    { identifier: "SCORE", base_type: "float", minimum: 0, maximum: 1000 },
  ],
} as unknown as TakenResponse;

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
      needed={[]}
      scopes={["results:write"]}
      onGiven={() => undefined}
    />
  );
}

/** platform/staff-interface/accessibility#Mark of a thousand */
test("a mark, a correction, and a score for a CAT engine that may be thousands are sent as typed, for the API to refuse", async () => {
  expect(
    await sentFrom(
      <MarkForm taken={TAKEN} onRecorded={() => undefined} />,
      "SCORE",
      "1.000",
    ),
  ).toEqual({ values: { SCORE: "1.000" } });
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
])(
  "a mark of $given is corrected beside what it gave, $shown",
  async ({ given, shown }) => {
    const outcomes = Object.entries({ SCORE: 12, ...given }).map(
      ([identifier, float]) => ({ identifier, value: { base: { float } } }),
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
  },
);

/** platform/staff-interface/accessibility#Ability with 3 decimals */
test("an ability whose range holds no thousand keeps its decimals", async () => {
  expect(
    await sentFrom(engineForm({ minimum: -4, maximum: 4 }), "SCORE", "-1,234"),
  ).toEqual({ value: -1.234 });
});

/** platform/staff-interface/actions#Mark recorded over a slow connection */
test.for([
  ["mark", <MarkForm taken={TAKEN} onRecorded={() => undefined} />, "SCORE"],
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
