import type { ExaminationInFull, Scope } from "@provatia/platform-client";
import { expect, onTestFinished, test } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ExaminationScreen } from "../../../../src/screens/examinations/examination.tsx";
import { shownTime } from "../../../../src/time/shown.ts";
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

/** What this year's examination and last year's share. */
const LAST_YEAR = {
  examination: "exm_0",
  title: "Biology",
  opens_at: "2026-01-10T02:00:00Z",
  same_test: true,
  items: 5,
  annulled: 0,
  annulled_titles: [],
  corrected_items: [],
};

/** This year's draft, of whose test version 1 is the latest. */
const THIS_YEAR: ExaminationInFull = {
  ...DRAFT,
  entries: 30,
  latest_test_version: 1,
  shared_items: [
    {
      ...LAST_YEAR,
      corrected_items: [{ item: "itm_4", version: 2, title: "Question 4" }],
    },
  ],
};

/** Its test, whose section holds `items`, and which has a question set. */
const assembledOf = (items: readonly object[]) => ({
  title: "Biology",
  parts: [
    {
      sections: [{ title: "Cells", items }, { question_set: { id: "sec_1" } }],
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
          ],
        },
      ],
    },
  ],
};

/**
 * The page of `draft` as who holds `scopes` sees it, whose test answers as
 * `held` says, by the end of its path; and what it sends. Once the draft is
 * given a version, it is read as holding that one, and nothing corrected.
 */
function shown({
  draft = THIS_YEAR,
  scopes = ["examinations:write", "content:read", "content:write"],
  held = {},
}: {
  readonly draft?: ExaminationInFull;
  readonly scopes?: readonly Scope[];
  readonly held?: Readonly<Record<string, unknown>>;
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
      return held[of];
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
          shared_items: [LAST_YEAR],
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
const USE = WORDS.useCorrected(1);

/** platform/staff-interface/examinations#Question corrected after last year's examination */
test("the page of a draft and the confirmation of its publication name what was corrected elsewhere, before the way to publish it so", async () => {
  const { host, sent } = shown({});
  await shownButton(host, USE);
  const lastYear = `${LAST_YEAR.title} (${shownTime(LAST_YEAR.opens_at, "en")})`;
  const said = `${WORDS.sameTestAs(lastYear)}. ${WORDS.correctedThere(1)}: Question 4`;
  expect(host.textContent).toContain(WORDS.correctedConsequences);
  expect(host.textContent.split(WORDS.correctedConsequences)[0]).toContain(
    said,
  );
  expect(filled(host)).toEqual([USE]);

  press(await shownButton(host, WORDS.publish(30)));
  await drawn();

  const dialog = document.querySelector("dialog");
  expect(dialog?.textContent).toContain(said);
  expect(filled(dialog ?? host)).toEqual([WORDS.publishUncorrected]);
  expect(sent).toEqual([]);
});

/** platform/staff-interface/examinations#Corrected question taken in one press */
test.for([
  ["assembled", {}, "versions", ASSEMBLY, WORDS.hasLatest(2)],
  [
    "assembled with a version chosen for the question",
    {
      assembly: {
        version: 1,
        assembly: assembledOf([{ item: "itm_4", version: 1 }]),
      },
    },
    "versions",
    assembledOf([{ item: "itm_4", version: 2 }]),
    WORDS.hasLatest(2),
  ],
  [
    "imported",
    { assembly: refused(409, "test_not_assembled"), questions: PLACED },
    "question-exchanges",
    { version: 1, questions: [{ place: "I4", item: "itm_4", version: 2 }] },
    WORDS.hasVersion(2),
  ],
] as const)(
  "one press gives a draft of a test that was %s the version of it with the corrected question",
  async ([, held, path, body, said]) => {
    const { host, sent } = shown({ held });
    press(await shownButton(host, USE));

    await expect
      .poll(() => host.textContent)
      .not.toContain(WORDS.correctedThere(1));
    expect(sent).toEqual([[`/v1/tests/tst_1/${path}`, body], GIVEN]);
    expect(filled(host)).toEqual([WORDS.publish(30)]);
    expect(document.querySelector(".staff-toast")?.textContent).toContain(said);
  },
);

test("a question corrected in two examinations is taken in the later version", async () => {
  const [one] = THIS_YEAR.shared_items ?? [];
  const twice = [3, 2].map((version) => ({
    ...(one ?? LAST_YEAR),
    examination: `exm_${String(version)}`,
    corrected_items: [{ item: "itm_4", version }],
  }));
  const assembly = assembledOf([{ item: "itm_4", version: 1 }]);
  const { host, sent } = shown({
    draft: { ...THIS_YEAR, shared_items: twice },
    held: { assembly: { version: 1, assembly } },
  });
  press(await shownButton(host, USE));

  await expect
    .poll(() => sent[0]?.[1])
    .toEqual(assembledOf([{ item: "itm_4", version: 3 }]));
});

/** platform/staff-interface/examinations#Corrected question of a question set */
test("a corrected question that the test holds in a question set leads to its page, which leads to the set", async () => {
  const [part] = ASSEMBLY.parts;
  const assembly = {
    ...ASSEMBLY,
    parts: [{ sections: part?.sections.slice(1) }],
  };
  const { host, sent } = shown({
    held: { assembly: { id: "tst_1", version: 1, assembly } },
  });
  press(await shownButton(host, USE));

  await expect.poll(() => window.location.pathname).toBe("/item-bank/itm_4");
  expect(sent).toEqual([]);
});

/** platform/staff-interface/examinations#Test changed while its draft waited */
test("a draft whose test has a later version says so and takes it, whether or not a question was corrected", async () => {
  const draft = {
    ...THIS_YEAR,
    latest_test_version: 2,
    shared_items: [],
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

test("a version that a colleague has stored meanwhile is shown, and none is stored after it", async () => {
  let latest = 1;
  const sent: string[] = [];
  answerRequests((asked, body) => {
    if (body !== undefined) {
      sent.push(asked);
    }
    if (asked.endsWith("/assembly")) {
      latest = 2;
      return { id: "tst_1", version: latest, assembly: ASSEMBLY };
    }
    return { ...THIS_YEAR, latest_test_version: latest };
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
});

/** platform/staff-interface/examinations#Corrected question read by a coordinator */
test("a coordinator who writes no content is told who takes the correction into the test", async () => {
  const { host } = shown({ scopes: ["examinations:write"] });
  await expect.poll(() => host.textContent).toContain(WORDS.authorCorrects);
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
