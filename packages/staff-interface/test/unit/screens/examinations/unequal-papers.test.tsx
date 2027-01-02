import type { ExaminationInFull, Scope } from "@provatia/platform-client";
import { expect, onTestFinished, test } from "vitest";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ExaminationScreen } from "../../../../src/screens/examinations/examination.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  press,
  refused,
  settle,
  showScreen,
} from "../../../support.tsx";
import { DRAFT } from "./support.ts";

const WORDS = ENGLISH.unequalPapers;

/** A draft whose candidates write 2 of 4 essays of 1, 2, 3, and 5 points. */
const UNEQUAL: ExaminationInFull = {
  ...DRAFT,
  paper_points: {
    least: 18,
    most: 23,
    sections: [{ title: "Essays", select: 2, items: 4 }],
  },
};

const RANK = { outcomes: ["SCORE"], shown_to_candidates: true };

/** Its test, with a pass mark where it has the outcome of one. */
const outlined = (hasPassMark: boolean, draws: boolean) => ({
  outcomes: ["SCORE", ...(hasPassMark ? ["PASS"] : [])].map((identifier) => ({
    identifier,
    cardinality: "single",
  })),
  parts: [],
  draws_items: draws,
  created_at: "2027-01-02T07:05:00Z",
});

/** What its test was assembled from, as far as this page reads it. */
const ASSEMBLY = { title: "Biology", score_scale: "points", parts: [] };

/**
 * The page of the draft as who holds `scopes` sees it, whose test's latest
 * version is `latest`, assembled from `assembly`; and what it sends. The first
 * answer to a change of `lost` never arrives, and where it is published
 * `meanwhile`, a change of the draft is refused.
 */
function shown({
  draft = UNEQUAL,
  hasPassMark = false,
  draws = true,
  scopes = ["examinations:write", "content:read", "content:write"],
  latest = 1,
  assembly = ASSEMBLY,
  lost,
  meanwhile = false,
}: {
  readonly draft?: ExaminationInFull;
  readonly hasPassMark?: boolean;
  readonly draws?: boolean;
  readonly scopes?: readonly Scope[];
  readonly latest?: number;
  readonly assembly?: object;
  readonly lost?: string;
  readonly meanwhile?: boolean;
}) {
  const path = window.location.pathname;
  onTestFinished(() => {
    history.replaceState(null, "", path);
  });
  const sent: [string, unknown][] = [];
  const isStored = () => sent.some(([path]) => path.endsWith("/versions"));
  let isGiven = false;
  answerRequests((asked, body) => {
    if (asked.startsWith("/v1/tests/tst_1?version=")) {
      return outlined(hasPassMark, draws);
    }
    if (asked === "/v1/tests/tst_1/assembly") {
      return { id: "tst_1", version: isStored() ? 2 : latest, assembly };
    }
    if (body !== undefined) {
      const isFirst = !sent.some(([path]) => path === asked);
      sent.push([asked, JSON.parse(body)]);
      if (isFirst && asked === lost) {
        return Response.error();
      }
      isGiven = asked === "/v1/examinations/exm_1";
      if (isGiven && meanwhile) {
        return refused(409, "examination_published");
      }
    }
    if (asked === "/v1/tests/tst_1/versions") {
      return { id: "tst_1", version: 2, assembly };
    }
    if (isGiven && meanwhile) {
      return { ...UNEQUAL, state: "published" };
    }
    return isGiven
      ? { ...draft, paper_points: undefined, test_version: 2 }
      : draft;
  });
  const { host } = showScreen(
    <ExaminationScreen
      id="exm_1"
      me={{ assignments: [], roles: ["administrator"], scopes }}
    />,
  );
  return { host, sent };
}

/** platform/staff-interface/examinations#Essays of unequal points before the publication */
test("an author has the test of a draft scored out of 100, and is told nothing more of the points", async () => {
  const { host, sent } = shown({});
  await expect
    .poll(() => host.textContent)
    .toContain("Candidates' papers are worth 18 to 23 points.");
  expect(host.textContent).toContain(WORDS.drawn("Essays", 2, 4));

  press(buttonOf(host, WORDS.even));

  await expect.poll(() => host.textContent).not.toContain(WORDS.worth(18, 23));
  expect(sent).toEqual([
    ["/v1/tests/tst_1/versions", { ...ASSEMBLY, score_scale: "out_of_100" }],
    ["/v1/examinations/exm_1", { test_version: 2 }],
  ]);
});

/** platform/staff-interface/examinations#Pass mark in points */
test.each([
  ["a pass mark in points", { assembly: { ...ASSEMBLY, pass_score: 12 } }],
  ["a later version", { latest: 3 }],
])(
  "of a test with %s, the change opens, and nothing is changed before",
  async (_, held) => {
    const { host, sent } = shown(held);
    await expect.poll(() => host.textContent).toContain(WORDS.even);

    press(buttonOf(host, WORDS.even));

    await expect
      .poll(() => window.location.pathname)
      .toBe("/item-bank/tst_1/revision");
    expect(sent).toEqual([]);
  },
);

/** platform/staff-interface/examinations#Draw that can decide who passes */
test.each([
  ["a rank", { draft: { ...UNEQUAL, rank: RANK } }, true],
  ["a pass mark", { hasPassMark: true }, true],
  ["neither", {}, false],
])(
  "the page of a draft with %s says whether the draw can decide who passes, also once the score is out of 100",
  async (_, held, isSaid) => {
    const { host } = shown(held);
    const isThere = () => host.textContent.includes(WORDS.drawnApart);
    await expect.poll(() => host.textContent).toContain(WORDS.worth(18, 23));
    expect(isThere()).toBe(isSaid);

    press(buttonOf(host, WORDS.even));

    await expect
      .poll(() => host.textContent)
      .not.toContain(WORDS.worth(18, 23));
    await expect.poll(isThere).toBe(isSaid);
  },
);

/** platform/staff-interface/examinations#Draw of questions of the same points */
test.each([
  ["draws", true],
  ["gives every candidate every question", false],
])(
  "the page of a ranked draft whose test %s says so, though every paper is worth the same",
  async (_, draws) => {
    const { host } = shown({ draft: { ...DRAFT, rank: RANK }, draws });
    await expect.poll(() => host.querySelector("h1")?.textContent).toBe("Mars");
    await drawn();

    await expect
      .poll(() => host.textContent.includes(WORDS.drawnApart))
      .toBe(draws);
  },
);

/** platform/staff-interface/examinations#Answer lost once the version is stored */
test.each(["/v1/tests/tst_1/versions", "/v1/examinations/exm_1"])(
  "a press whose answer from %s was lost is carried on by the next, which repeats that alone",
  async (lost) => {
    const { host, sent } = shown({ lost });
    await expect.poll(() => host.textContent).toContain(WORDS.even);
    press(buttonOf(host, WORDS.even));
    await expect
      .poll(() => host.querySelector("[role=alert]")?.textContent)
      .toBeTruthy();
    settle();

    press(buttonOf(host, WORDS.even));

    await expect
      .poll(() => host.textContent)
      .not.toContain(WORDS.worth(18, 23));
    const paths = sent.map(([path]) => path);
    expect(paths.filter((path) => path === lost)).toHaveLength(2);
    expect(paths).toHaveLength(3);
  },
);

/** platform/staff-interface/examinations#Draft given another test meanwhile */
test("a draft that a colleague has given another test meanwhile is offered the next version of that one", async () => {
  const sent: [string, unknown][] = [];
  const isRefused = () =>
    sent.some(([path]) => path === "/v1/examinations/exm_1");
  answerRequests((asked, body) => {
    const test = isRefused() ? "tst_2" : "tst_1";
    if (body !== undefined) {
      const wasRefused = isRefused();
      sent.push([asked, JSON.parse(body)]);
      if (asked === "/v1/examinations/exm_1" && !wasRefused) {
        return refused(412, "precondition_failed");
      }
    }
    if (asked.includes("?version=")) {
      return outlined(false, true);
    }
    return asked.endsWith("/assembly")
      ? { id: test, version: 1, assembly: { ...ASSEMBLY, title: test } }
      : asked.endsWith("/versions")
        ? { id: test, version: test === "tst_1" ? 3 : 2 }
        : { ...UNEQUAL, test };
  });
  const { host } = showScreen(
    <ExaminationScreen
      id="exm_1"
      me={{
        assignments: [],
        roles: ["administrator"],
        scopes: ["examinations:write", "content:read", "content:write"],
      }}
    />,
  );
  await expect.poll(() => host.textContent).toContain(WORDS.even);
  press(buttonOf(host, WORDS.even));
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBeTruthy();
  await drawn();
  settle();

  press(buttonOf(host, WORDS.even));

  await expect
    .poll(() => sent.slice(2))
    .toEqual([
      [
        "/v1/tests/tst_2/versions",
        { ...ASSEMBLY, title: "tst_2", score_scale: "out_of_100" },
      ],
      ["/v1/examinations/exm_1", { test_version: 2 }],
    ]);
});

/** platform/staff-interface/actions#Draft published before its papers are made even */
test("the page of a draft that a colleague has published meanwhile says why its papers were not made even", async () => {
  const { host } = shown({ meanwhile: true });
  await expect.poll(() => host.textContent).toContain(WORDS.even);

  press(buttonOf(host, WORDS.even));

  await expect.poll(() => host.textContent).not.toContain(WORDS.even);
  expect(host.querySelector("[role=alert]")?.textContent).toBe(
    ENGLISH.problems.examination_published,
  );
});

test("who writes no content is told of the points, and offered nothing", async () => {
  const { host } = shown({ scopes: ["examinations:write"] });
  await expect.poll(() => host.textContent).toContain(WORDS.worth(18, 23));
  await drawn();
  expect(host.textContent).not.toContain(WORDS.even);
});
