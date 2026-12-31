import type {
  ExaminationInFull,
  Scope,
  SupersededContent,
} from "@provatia/platform-client";
import { expect, onTestFinished, test } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ExaminationScreen } from "../../../../src/screens/examinations/examination.tsx";
import { Toasts } from "../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  press,
  refused,
  shownButton,
  showScreen,
} from "../../../support.tsx";
import { DRAFT } from "./support.ts";

const WORDS = EXAMINATIONS.examinations;
const RESULTS = EXAMINATIONS.results;

/** Version 1 of `id`, of which there is version `latest`. */
const superseded = (
  id: string,
  kind: SupersededContent["kind"],
  title: string,
  latest = 2,
): SupersededContent => ({
  id,
  kind,
  title,
  version: 1,
  latest_version: latest,
});

const QUESTION = superseded("itm_4", "item", "Question 4");
const PASSAGE = superseded("stm_1", "stimulus", "Moons");
const SET = superseded("sec_1", "section", "Planets");

/** The passage, as who does not read the item bank is told of it. */
const UNTITLED: SupersededContent = {
  id: "stm_1",
  kind: "stimulus",
  version: 1,
  latest_version: 2,
};

/** A draft of which nobody has sat, and version 1 of whose test is the latest. */
const PROOFREAD: ExaminationInFull = {
  ...DRAFT,
  entries: 30,
  latest_test_version: 1,
  shared_items: [],
  superseded_content: [QUESTION, PASSAGE],
};

/** Its test, whose section holds `items`, and which has a question set. */
const assembledOf = (items: readonly object[]) => ({
  title: "Biology",
  parts: [
    {
      sections: [{ title: "Cells", items }, { question_set: "sec_1" }],
    },
  ],
});

/** As an author assembled it, who chose the version of one question. */
const ASSEMBLY = assembledOf([
  { item: "itm_3", version: 1 },
  { item: "itm_4" },
]);

/** Its questions, had it been imported. */
const PLACED = {
  version: 1,
  parts: [
    {
      sections: [
        {
          questions: [
            { place: "I3", item: "itm_3", version: 1, exchangeable: true },
            { place: "I4", item: "itm_4", version: 1, exchangeable: true },
            { place: "I5", item: "itm_5", version: 1, exchangeable: false },
          ],
        },
      ],
    },
  ],
};

/**
 * The page of `draft` as who holds `scopes` sees it, whose test answers as
 * `held` says, by the end of its path; and what it sends. Once the draft is
 * given a version, it is read as holding that one, and `left` before a
 * correction.
 */
function shown({
  draft = PROOFREAD,
  scopes = ["examinations:write", "content:read", "content:write"],
  held = {},
  left = [],
}: {
  readonly draft?: ExaminationInFull;
  readonly scopes?: readonly Scope[];
  readonly held?: Readonly<Record<string, unknown>>;
  readonly left?: readonly SupersededContent[];
}) {
  const path = window.location.pathname;
  onTestFinished(() => {
    history.replaceState(null, "", path);
  });
  const sent: [string, unknown][] = [];
  let version: number | undefined;
  answerRequests((asked, body) => {
    if (body !== undefined) {
      sent.push([asked, JSON.parse(body)]);
    }
    const of = asked.replace("/v1/tests/tst_1/", "");
    if (of in held) {
      const answer = held[of];
      return typeof answer === "function"
        ? (answer as (sent?: string) => unknown)(body)
        : answer;
    }
    if (of === "assembly") {
      return { id: "tst_1", version: 1, assembly: ASSEMBLY };
    }
    if (of === "versions" || of === "question-exchanges") {
      return { id: "tst_1", version: 2 };
    }
    if (body !== undefined && asked === `/v1/examinations/${DRAFT.id}`) {
      ({ test_version: version } = JSON.parse(body) as typeof DRAFT);
    }
    return version === undefined
      ? draft
      : {
          ...draft,
          test_version: version,
          latest_test_version: version,
          superseded_content: left,
        };
  });
  const { host } = showScreen(
    <Toasts>
      <ExaminationScreen
        id={DRAFT.id}
        me={{ assignments: [], roles: ["coordinator"], scopes }}
      />
    </Toasts>,
  );
  return { host, sent };
}

/** The buttons of `host` that are filled. */
const filled = (host: HTMLElement) =>
  [...host.querySelectorAll<HTMLElement>("[data-variant=primary]")].map(
    (button) => button.textContent,
  );

const GIVEN = [`/v1/examinations/${DRAFT.id}`, { test_version: 2 }];
const USE = WORDS.useCorrected;

/** What the page or the dialog `shows` names as corrected, a kind in a line. */
const named = (shows: ParentNode) =>
  [...shows.querySelectorAll(`[aria-label="${WORDS.correctedSince}"] li`)].map(
    (line) => line.textContent,
  );

/** platform/staff-interface/examinations#Question corrected before anybody sat */
test("the page of a draft and the confirmation of its publication name what was corrected since, by kind, before the way to publish it so", async () => {
  const set = [SET, superseded("sec_2", "section", "Rings")];
  const draft = {
    ...PROOFREAD,
    superseded_content: [QUESTION, PASSAGE, ...set],
  };
  const { host, sent } = shown({ draft });
  await shownButton(host, USE);
  const said = [
    "1 question: Question 4",
    "1 passage: Moons",
    "2 question sets: Planets; Rings",
  ];
  expect(named(host)).toEqual(said);
  expect(filled(host)).toEqual([USE]);

  press(await shownButton(host, WORDS.publish(30)));
  await drawn();

  const dialog = document.querySelector("dialog") ?? host;
  expect(named(dialog)).toEqual(said);
  expect(filled(dialog)).toEqual([WORDS.publishUncorrected]);
  expect(sent).toEqual([]);
});

test("of more corrected questions than ten the first ten are named", async () => {
  const many = Array.from({ length: 11 }, (_, at) =>
    superseded(`itm_${String(at)}`, "item", `Q${String(at)}`),
  );
  const { host } = shown({ draft: { ...PROOFREAD, superseded_content: many } });
  await shownButton(host, USE);
  expect(named(host)).toEqual([
    "11 questions: Q0; Q1; Q2; Q3; Q4; Q5; Q6; Q7; Q8; Q9; …",
  ]);
});

/** The answer to who asks for the assembly of a test that has none. */
const IMPORTED = {
  assembly: () => refused(409, "test_not_assembled"),
  questions: PLACED,
};

/**
 * platform/staff-interface/examinations#Corrections taken in one press
 * platform/staff-interface/examinations#Passage alone corrected
 * platform/staff-interface/examinations#Question set changed
 */
test.for([
  [
    "a question and a passage of an assembled test",
    [QUESTION, PASSAGE],
    {},
    ["versions", ASSEMBLY],
    WORDS.hasLatest(2),
  ],
  [
    "a question and a set, each in a version chosen for an assembled test",
    [superseded("itm_4", "item", "Question 4", 3), SET],
    {
      assembly: {
        version: 1,
        assembly: {
          title: "Biology",
          parts: [
            {
              sections: [
                { title: "Cells", items: [{ item: "itm_4", version: 1 }] },
                { question_set: "sec_1", version: 1 },
              ],
            },
          ],
        },
      },
    },
    [
      "versions",
      {
        title: "Biology",
        parts: [
          {
            sections: [
              { title: "Cells", items: [{ item: "itm_4", version: 3 }] },
              { question_set: "sec_1", version: 2 },
            ],
          },
        ],
      },
    ],
    WORDS.hasLatest(2),
  ],
  [
    "a passage of an assembled test",
    [PASSAGE],
    {},
    ["versions", ASSEMBLY],
    WORDS.hasLatest(2),
  ],
  [
    "a set of an assembled test",
    [SET],
    {},
    ["versions", ASSEMBLY],
    WORDS.hasLatest(2),
  ],
  [
    "a question, one of a set, and a passage of an imported test",
    [QUESTION, superseded("itm_5", "item", "Question 5"), PASSAGE],
    IMPORTED,
    [
      "question-exchanges",
      {
        version: 1,
        questions: [{ place: "I4", item: "itm_4", version: 2 }],
        question_sets: [],
      },
    ],
    WORDS.hasVersion(2),
  ],
  [
    "a passage of an imported test",
    [PASSAGE],
    IMPORTED,
    ["question-exchanges", { version: 1, questions: [], question_sets: [] }],
    WORDS.hasVersion(2),
  ],
  [
    "a set of a test made from a template",
    [SET],
    IMPORTED,
    [
      "question-exchanges",
      {
        version: 1,
        questions: [],
        question_sets: [{ question_set: "sec_1", version: 2 }],
      },
    ],
    WORDS.hasVersion(2),
  ],
] as const)(
  "one press gives a draft the version of its test that has %s corrected",
  async ([, corrected, held, [path, body], said]) => {
    const draft = { ...PROOFREAD, superseded_content: [...corrected] };
    const { host, sent } = shown({ draft, held });
    press(await shownButton(host, USE));

    await expect.poll(() => named(host)).toEqual([]);
    expect(sent).toEqual([[`/v1/tests/tst_1/${path}`, body], GIVEN]);
    expect(filled(host)).toEqual([WORDS.publish(30)]);
    expect(document.querySelector(".staff-toast")?.textContent).toContain(said);
  },
);

/** platform/staff-interface/examinations#Correction that gives other points */
test.each([
  ["the rest is taken without it", [QUESTION, PASSAGE, SET], ["itm_4"]],
  ["no version is stored for it alone", [SET], []],
])(
  "a question set that gives other points than an imported test counts is named, and %s",
  async (_, corrected, taken) => {
    const { host, sent } = shown({
      draft: { ...PROOFREAD, superseded_content: corrected },
      held: {
        ...IMPORTED,
        "question-exchanges": (body: string) =>
          body.includes("sec_1")
            ? refused(422, "invalid_request", ["/question_sets/0/version"])
            : { id: "tst_1", version: 2 },
      },
      left: [SET],
    });
    press(await shownButton(host, USE));

    await expect
      .poll(() => host.textContent)
      .toContain(
        `${WORDS.givesOtherPoints}: Planets. ${WORDS.givePointsBefore}`,
      );
    await expect.poll(() => named(host)).toEqual(["1 question set: Planets"]);
    const path = "/v1/tests/tst_1/question-exchanges";
    const questions = taken.map((item) => ({ place: "I4", item, version: 2 }));
    const set = { question_set: "sec_1", version: 2 };
    expect(sent).toEqual([
      [path, { version: 1, questions, question_sets: [set] }],
      ...taken.flatMap(() => [
        [path, { version: 1, questions, question_sets: [] }],
        GIVEN,
      ]),
    ]);
    expect(host.querySelector("[role=alert]")).toBeNull();
  },
);

/** platform/staff-interface/examinations#Corrected question of a question set */
test.for([
  [
    "an assembled",
    "itm_4",
    { assembly: { version: 1, assembly: assembledOf([{ item: "itm_3" }]) } },
  ],
  ["an imported", "itm_5", IMPORTED],
] as const)(
  "a corrected question that %s test holds in a question set alone leads to its page, which leads to the set",
  async ([, item, held]) => {
    const { host, sent } = shown({
      draft: {
        ...PROOFREAD,
        superseded_content: [superseded(item, "item", "Question 4")],
      },
      held,
    });
    press(await shownButton(host, USE));

    await expect
      .poll(() => window.location.pathname)
      .toBe(`/item-bank/${item}`);
    expect(sent).toEqual([]);
  },
);

/** platform/staff-interface/examinations#Test changed while its draft waited */
test("a draft whose test has a later version says so and takes it, whether or not anything it holds was corrected", async () => {
  const draft = {
    ...PROOFREAD,
    latest_test_version: 2,
    superseded_content: [],
  };
  const { host, sent } = shown({ draft, scopes: ["examinations:write"] });
  const use = await shownButton(host, WORDS.useTestVersion(2));
  expect(host.textContent).toContain(WORDS.earlierVersion(1, 2));
  expect(filled(host)).toEqual([WORDS.publish(30)]);

  press(await shownButton(host, WORDS.publish(30)));
  await drawn();
  const dialog = document.querySelector("dialog");
  expect(dialog?.textContent).toContain(WORDS.earlierVersion(1, 2));
  press(buttonOf(dialog ?? host, "Cancel"));

  press(use);
  await expect
    .poll(() => host.textContent)
    .not.toContain(WORDS.earlierVersion(1, 2));
  expect(sent).toEqual([GIVEN]);
});

test.each(["an assembled", "an imported"])(
  "a version of %s test stored meanwhile, as in a second window, is shown, and none is stored after it",
  async (kind) => {
    let latest = 1;
    const sent: string[] = [];
    answerRequests((asked, body) => {
      if (body !== undefined) {
        sent.push(asked);
      }
      if (asked.endsWith("/assembly") && kind === "an imported") {
        return IMPORTED.assembly();
      }
      if (asked.endsWith("/assembly") || asked.endsWith("/questions")) {
        latest = 2;
        return { ...PLACED, id: "tst_1", version: latest, assembly: ASSEMBLY };
      }
      return { ...PROOFREAD, latest_test_version: latest };
    });
    const { host } = showScreen(
      <ExaminationScreen
        id={DRAFT.id}
        me={{
          assignments: [],
          roles: ["administrator"],
          scopes: ["examinations:write", "content:write"],
        }}
      />,
    );
    press(await shownButton(host, USE));

    await shownButton(host, WORDS.useTestVersion(2));
    expect(sent).toEqual([]);
  },
);

/** platform/staff-interface/examinations#Corrections read by a coordinator */
test("a coordinator who writes no content is told what was corrected and who takes it into the test", async () => {
  const { host } = shown({
    draft: { ...PROOFREAD, superseded_content: [UNTITLED] },
    scopes: ["examinations:write"],
  });
  await expect.poll(() => host.textContent).toContain(WORDS.authorCorrects);
  expect(named(host)).toEqual(["1 passage"]);
  expect(host.textContent).not.toContain(USE);
});

/** platform/staff-interface/examinations#Practice test whose key was corrected elsewhere */
test.for([
  ["at completion", { results_released: "at_completion" }, true],
  [
    "and released once",
    {
      results_released: "by_staff",
      first_released_at: "2026-12-05T09:00:00Z",
    },
    true,
  ],
  ["and not released yet", { results_released: "by_staff" }, false],
] as const)(
  "the page of an examination with its results %s names what was corrected and is not used there to who may rescore it",
  async ([, of, isSaid]) => {
    const asked = answerRequests((path) =>
      path.includes("/corrected-content")
        ? {
            data: [
              { id: "itm_4", kind: "item", title: "Question 4", version: 2 },
            ],
          }
        : { ...DRAFT, ...of, state: "published" },
    );
    const show = (scopes: readonly Scope[]) =>
      showScreen(
        <ExaminationScreen
          id={DRAFT.id}
          me={{ assignments: [], roles: ["administrator"], scopes }}
        />,
      ).host;
    const host = show(["results:write"]);
    await expect.poll(() => host.querySelector("h1")).not.toBeNull();
    await expect
      .poll(() => host.textContent.includes("Question 4"))
      .toBe(isSaid);
    expect(host.textContent.includes(RESULTS.correctedNotUsed)).toBe(isSaid);
    expect(host.textContent.includes(RESULTS.useCorrection)).toBe(isSaid);

    const before = asked().length;
    const other = show(["results:read"]);
    await expect.poll(() => other.querySelector("h1")).not.toBeNull();
    await drawn();
    expect(
      asked()
        .slice(before)
        .filter((path) => path.includes("/corrected-content")),
    ).toEqual([]);
  },
);
