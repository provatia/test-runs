import { AttemptCompletedEvent, type AttemptId } from "@provatia/player";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ReadsOfScreen } from "../../../../src/api/reads.tsx";
import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as ITEM_BANK } from "../../../../src/locales/item-bank/english.ts";
import { ContentScreen } from "../../../../src/screens/item-bank/content.tsx";
import { NotRun } from "../../../../src/screens/item-bank/description.tsx";
import { ItemBank } from "../../../../src/screens/item-bank/list.tsx";
import { PreviewScreen } from "../../../../src/screens/item-bank/preview.tsx";
import {
  KeptEarlier,
  WhereUsed,
} from "../../../../src/screens/item-bank/used.tsx";
import { shownMoment } from "../../../../src/time/shown.ts";
import {
  answerRequests,
  buttonOf,
  drawn,
  notEditable,
  press,
  refused,
  shownButton,
  showScreen,
} from "../../../support.tsx";

/** platform/staff-interface/questions#Preview while the kernel is out of reach */
test("a preview that no option would mend is offered again, and asks for no option", async () => {
  const requests = answerRequests((path) =>
    path.endsWith("/description")
      ? { title: "Mars" }
      : refused(503, "kernel_unavailable"),
  );
  const { host } = showScreen(<PreviewScreen id="itm_1" version={1} />);
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(ENGLISH.problems.kernel_unavailable);
  expect(host.querySelector("input")).toBeNull();
  press(buttonOf(host, ITEM_BANK.itemBank.previewAgain));
  await expect
    .poll(() => requests().filter((path) => path === "/v1/previews"))
    .toHaveLength(2);
});

/** platform/staff-interface/questions#Preview of content that declares no context */
test.for([
  ["no context variable", false],
  ["a context variable", true],
] as const)(
  "a preview of content that declares %s offers what it can be given",
  async ([, declaresContext]) => {
    answerRequests((path) =>
      path.endsWith("/description")
        ? { title: "Mars", declares_context: declaresContext }
        : { id: "prv_1", kernel_url: window.location.origin },
    );
    const { host } = showScreen(<PreviewScreen id="itm_1" version={1} />);
    await expect.poll(() => host.querySelector(".staff-player")).not.toBeNull();
    expect(
      [...host.querySelectorAll(".staff-actions button")].map(
        ({ textContent }) => textContent,
      ),
    ).toEqual([
      ITEM_BANK.itemBank.previewAgain,
      ...(declaresContext ? [ITEM_BANK.itemBank.previewOptions] : []),
    ]);
  },
);

/** platform/staff-interface/questions#Test that says at its end who has passed */
test.for([
  ["test", "tst_1", ` ${ITEM_BANK.itemBank.previewTestEnd}`],
  ["question", "itm_1", ""],
] as const)(
  "the end of the preview of a %s says of a test alone when candidates read what it says there",
  async ([, id, more]) => {
    answerRequests((path) =>
      path === "/v1/previews"
        ? { id: "prv_1", kernel_url: window.location.origin }
        : path.endsWith("/description")
          ? { title: "Mars" }
          : { candidate_needs: { scores: [], parts: [] } },
    );
    const { host } = showScreen(<PreviewScreen id={id} version={1} />);
    const player = () => host.querySelector("provatia-player");
    await expect.poll(player).not.toBeNull();
    player()?.dispatchEvent(
      new AttemptCompletedEvent("att_1" as AttemptId, "ended", true),
    );
    await expect
      .poll(() => host.querySelector("[role=status]")?.textContent)
      .toBe(`${ITEM_BANK.itemBank.previewCompleted}${more}`);
  },
);

/** platform/staff-interface/questions#Test of two parts to choose from */
test("a preview begins with every part that candidates choose, which its context names", async () => {
  const variable = "CHOSEN_PARTS";
  const begun: unknown[] = [];
  answerRequests((path, body) => {
    if (path === "/v1/previews") {
      begun.push(JSON.parse(body ?? ""));
      return { id: "prv_1", kernel_url: window.location.origin };
    }
    return path.endsWith("/description")
      ? { title: "English", declares_context: true }
      : {
          candidate_needs: {
            scores: [],
            parts: [
              { identifier: "LISTENING", variable },
              { identifier: "READING", variable },
            ],
          },
        };
  });
  const { host } = showScreen(<PreviewScreen id="tst_1" version={1} />);
  await expect.poll(() => host.querySelector(".staff-player")).not.toBeNull();
  expect(begun).toEqual([
    {
      test: "tst_1",
      test_version: 1,
      context_values: {
        CHOSEN_PARTS: { list: { identifier: ["LISTENING", "READING"] } },
      },
    },
  ]);
  press(buttonOf(host, ITEM_BANK.itemBank.previewOptions));
  await expect
    .poll(() =>
      ["variable-0", "value-0"].map(
        (name) => host.querySelector<HTMLInputElement>(`[name=${name}]`)?.value,
      ),
    )
    .toEqual([variable, "LISTENING READING"]);
});

test.for<[string, readonly string[], boolean]>([
  ["content_not_deliverable", [], false],
  ["invalid_request", ["/test_version"], false],
  ["invalid_request", ["/cat_engine_credentials"], true],
])(
  "a preview refused with %s at %s asks for what it can be given: %s",
  async ([code, fields, asks]) => {
    answerRequests((path) =>
      path.endsWith("/description")
        ? { title: "Mars", declares_context: false }
        : refused(422, code, fields),
    );
    const { host } = showScreen(<PreviewScreen id="itm_1" version={1} />);
    await expect
      .poll(() => host.querySelector("[role=alert]")?.textContent)
      .toBeTruthy();
    expect(host.querySelector("form") !== null).toBe(asks);
    expect(
      [...host.querySelectorAll("button")].some(
        ({ textContent }) => textContent === ITEM_BANK.itemBank.previewAgain,
      ),
    ).toBe(!asks);
  },
);

test("a page that holds only what a preview made leads back to the one before", async () => {
  answerRequests((path) =>
    path.includes("cursor=")
      ? { data: [] }
      : path.includes("kind=test")
        ? {
            data: [
              {
                id: "tst_01m92px12yf8qvgv88322cfnjs",
                kind: "test",
                qti_identifier: "planets",
                title: "Planets",
                version: 1,
                created_at: "2026-12-05T09:00:00Z",
              },
            ],
            next_cursor: "c2",
          }
        : { data: [] },
  );
  const { host } = showScreen(<ItemBank />);
  const { next, previous, number } = ENGLISH.pages;
  await expect.poll(() => host.textContent).toContain("Planets");
  press(buttonOf(host, next));
  await expect.poll(() => host.textContent).toContain(number(2));
  expect(host.textContent).not.toContain(ITEM_BANK.itemBank.beginning);
  press(buttonOf(host, previous));
  await expect.poll(() => host.textContent).toContain("Planets");
});

/** platform/staff-interface/questions#Question paper of a class test */
test("the questions stand first, under a heading that offers to paste others, and then the passages, the question sets, and the tests", async () => {
  answerRequests((path) => {
    const kind = new URL(path, "http://staff").searchParams.get("kind");
    if (kind === null) {
      return { data: [] };
    }
    return {
      data: [
        {
          id: kind,
          kind,
          qti_identifier: kind,
          title: `Mars, ${kind}`,
          version: 1,
          created_at: "2026-12-05T09:00:00Z",
        },
      ],
    };
  });
  const { host } = showScreen(<ItemBank />);
  await expect
    .poll(() =>
      [...host.querySelectorAll("h1, h2, .staff-section li a")].map(
        ({ textContent }) => textContent,
      ),
    )
    .toEqual([
      "Questions",
      "Mars, item",
      "Passages",
      "Mars, stimulus",
      "Question sets",
      "Mars, section",
      "Tests",
      "Mars, test",
    ]);
  // Those that a menu holds are not among them.
  expect(
    [...host.querySelectorAll(".staff-actions > a")].map((link) =>
      link.getAttribute("href"),
    ),
  ).toEqual([
    "/item-bank/new-test",
    "/item-bank/questions/paste",
    "/item-bank/questions/new",
  ]);
  const chosenFrom = () =>
    [...host.querySelectorAll("li")]
      .filter((row) => row.querySelector("input[type=checkbox]") !== null)
      .map((row) => row.querySelector("a")?.textContent);
  expect(chosenFrom()).toEqual([]);
  press(await shownButton(host, ENGLISH.more));
  press(await shownButton(host, ITEM_BANK.itemBank.exportSome));
  await expect.poll(chosenFrom).toEqual(["Mars, item"]);
});

test("an item bank without content offers writing a question first, and pasting, a passage, a package, and a template beside it", async () => {
  answerRequests(() => ({ data: [] }));
  const { host } = showScreen(<ItemBank />);
  await expect
    .poll(() =>
      [...host.querySelectorAll("a")].map((link) => link.getAttribute("href")),
    )
    .toEqual([
      "/item-bank/questions/new",
      "/item-bank/questions/paste",
      "/item-bank/passages/new",
      "/item-bank/import",
      "/item-bank/templates",
    ]);
});

test.for([true, false])(
  "rescoring what a question scored is led to only for who may change results: %s",
  async (mayRescore) => {
    answerRequests((path) =>
      path.endsWith("/references")
        ? {
            data: [
              {
                id: "tst_1",
                kind: "test",
                title: "Planets",
                version: 1,
                referenced_versions: [1],
                examinations: 1,
              },
            ],
          }
        : {
            data: [
              {
                id: "exm_1",
                title: "Planets, June",
                state: "closed",
                opens_at: "2026-06-01T01:00:00Z",
                versions: [1],
                started: 5,
                released: 0,
              },
            ],
          },
    );
    const { host } = showScreen(
      <WhereUsed
        content={{
          id: "itm_1",
          kind: "item",
          title: "Red planet",
          qti_identifier: "red",
          version: 2,
          created_at: "2026-12-05T09:00:00Z",
        }}
        scopes={[
          "content:read",
          "content:write",
          "examinations:read",
          ...(mayRescore ? (["results:write"] as const) : []),
        ]}
      />,
    );
    const leadsTo = (address: string) =>
      host.querySelector(`a[href="${address}"]`) !== null;
    await expect.poll(() => leadsTo("/item-bank/tst_1/revision")).toBe(true);
    await drawn();
    expect(leadsTo("/examinations/exm_1/results/rescoring")).toBe(mayRescore);
  },
);

/** platform/staff-interface/questions#Passage of an open and of a closed examination */
test.for([true, false])(
  "a corrected passage names each examination that presents it, and leads from an open one to using it who may rescore: %s",
  async (mayRescore) => {
    const examination = (id: string, title: string, state: string) => ({
      id,
      title,
      state,
      opens_at: "2026-06-01T01:00:00Z",
      versions: [1],
      annulled: false,
      started: 5,
      released: 0,
    });
    answerRequests((path) => ({
      data: path.endsWith("/references")
        ? []
        : [
            examination("exm_2", "Planets, July", "published"),
            examination("exm_1", "Planets, June", "closed"),
          ],
    }));
    const { host } = showScreen(
      <WhereUsed
        content={{
          id: "stm_1",
          kind: "stimulus",
          title: "Moons",
          qti_identifier: "moons",
          version: 2,
          created_at: "2026-12-05T09:00:00Z",
        }}
        scopes={[
          "content:read",
          "examinations:read",
          ...(mayRescore ? (["results:write"] as const) : []),
        ]}
      />,
    );
    const words = ITEM_BANK.used;
    await expect
      .poll(() => host.querySelector("h2")?.textContent)
      .toBe(words.usePassage);
    expect(host.textContent).toContain(words.reachesWhoBegins(2));
    expect(host.textContent.includes(words.byAdministrator)).toBe(!mayRescore);
    const rows = [...host.querySelectorAll(".provatia-row")];
    expect(
      rows.map((row) => [
        row.textContent.includes(words.holds("1")),
        row.querySelector('a[href$="/results/rescoring"]')?.textContent,
      ]),
    ).toEqual([
      [true, mayRescore ? words.useVersion(2) : undefined],
      [true, undefined],
    ]);
    expect(host.textContent).not.toContain(words.annul);
  },
);

/** The changed test "Planets", whose latest version is 2. */
const CHANGED = {
  id: "tst_1",
  kind: "test",
  title: "Planets",
  qti_identifier: "planets",
  version: 2,
  created_at: "2026-12-05T09:00:00Z",
} as const;

/** An examination of {@link CHANGED} that opens far in the future. */
const offering = (title: string, state: string, version: number) => ({
  id: title,
  title,
  state,
  opens_at: "2126-06-01T01:00:00Z",
  versions: [version],
  annulled: false,
  started: 0,
  released: 0,
});

/** platform/staff-interface/tests#Time limit changed on the eve of an examination */
test.for([true, false])(
  "a changed test names the published examinations that keep an earlier version, and leads to another like one where that is allowed: %s",
  async (mayMake) => {
    answerRequests(() => ({
      data: [
        offering("July", "published", 2),
        offering("June", "published", 1),
        offering("May", "closed", 1),
      ],
    }));
    const { host } = showScreen(
      <KeptEarlier
        test={CHANGED}
        scopes={[
          "content:read",
          ...(mayMake ? (["examinations:write"] as const) : []),
        ]}
      />,
    );
    const { used } = ITEM_BANK;
    await expect.poll(() => host.textContent).toContain("June");
    expect(host.textContent).toContain(used.keptAsPublished);
    expect(host.textContent).toContain(
      `${used.keeps("1")}. ${used.opens(shownMoment("2126-06-01T01:00:00Z", "en"))}.`,
    );
    expect(host.textContent).not.toMatch(/July|May/u);
    expect(
      host.querySelector("a[href='/examinations/new?like=June']") !== null,
    ).toBe(mayMake);
  },
);

/** platform/staff-interface/tests#Nothing that goes on with an earlier version */
test("a changed test whose examinations are closed or have its latest version names none", async () => {
  const requests = answerRequests(() => ({
    data: [offering("July", "published", 2), offering("May", "closed", 1)],
  }));
  const { host } = showScreen(
    <KeptEarlier test={CHANGED} scopes={["content:read"]} />,
  );
  await expect.poll(requests).toHaveLength(1);
  await drawn();
  expect(host.textContent).toBe("");
});

/** platform/staff-interface/questions#Item written for another system */
test("what of a version cannot be run is told in plain words, with its place", () => {
  const { host } = showScreen(
    <NotRun
      extensions={[
        { kind: "qti-custom-operator", line: 12, column: 5 },
        { kind: "qti-selection", line: 4, column: 7 },
        { kind: "qti-custom-interaction", title: "Map", line: 6, column: 5 },
      ]}
    />,
  );
  expect(
    [...host.querySelectorAll("li")].map(({ textContent }) => textContent),
  ).toEqual([
    "A step of the scoring at line 12, column 5",
    "The choice of a section's questions at line 4, column 7",
    "A question at line 6, column 5 in “Map”",
  ]);
  expect(host.querySelector(".provatia-notice")?.textContent).toContain(
    ITEM_BANK.itemBank.cannotRun,
  );
});

/** platform/staff-interface/questions#Kinds of question of a test */
test("the page of a test names the kinds of question it asks", async () => {
  answerRequests((path) =>
    path.endsWith("/description")
      ? {
          title: "Planets",
          question_kinds: ["choice", "essay"],
          outcomes: [],
          vendor_extensions: [],
        }
      : path.endsWith("/assembly")
        ? refused(404, "not_found")
        : {
            id: "tst_1",
            kind: "test",
            title: "Planets",
            qti_identifier: "planets",
            version: 1,
            created_at: "2026-12-01T08:00:00Z",
          },
  );
  const { host } = showScreen(
    <ContentScreen id="tst_1" scopes={["content:read", "content:write"]} />,
  );
  const { choice, essay } = ENGLISH.content.questionKinds;
  await expect
    .poll(() => host.querySelector(".staff-lead")?.textContent)
    .toContain(
      `Test \u00b7 ${choice}, ${essay.toLowerCase()} \u00b7 version 1`,
    );
});

/** platform/staff-interface/questions#Item written for another system */
test.for([true, false])(
  "an item is offered for preview unless a part of it is another system's: %s",
  async (isOfAnother) => {
    answerRequests((path) =>
      path.endsWith("/description")
        ? {
            title: "Planets",
            companion_materials: [],
            question_kinds: ["choice"],
            outcomes: [],
            vendor_extensions: isOfAnother
              ? [{ kind: "qti-custom-operator", line: 12, column: 5 }]
              : [],
          }
        : path.startsWith("/v1/questions/")
          ? notEditable("qti-custom-operator is nothing a question holds")
          : /\/(references|examinations|topics)$/.test(path)
            ? { data: [] }
            : {
                id: "itm_1",
                kind: "item",
                title: "Planets",
                qti_identifier: "planets",
                version: 1,
                created_at: "2026-12-01T08:00:00Z",
              },
    );
    const { host } = showScreen(
      <ContentScreen id="itm_1" scopes={["content:read", "content:write"]} />,
    );
    await expect
      .poll(() => host.textContent)
      .toContain(ENGLISH.content.questionKinds.choice);
    expect(
      [...host.querySelectorAll("a")].some(
        ({ textContent }) => textContent === ITEM_BANK.itemBank.preview,
      ),
    ).toBe(!isOfAnother);
    // Nor does the page say at once that it cannot be run and that it works.
    expect(host.textContent.includes(ITEM_BANK.notChanged.works)).toBe(
      !isOfAnother,
    );
  },
);

test("a search that is refused says so once, and not that nothing was found", async () => {
  let isRefused = false;
  answerRequests((path) =>
    isRefused
      ? Promise.reject(new TypeError("Failed to fetch"))
      : {
          data:
            path.startsWith("/v1/content?") && !path.includes("title=")
              ? [
                  {
                    id: "itm_1",
                    kind: "item",
                    qti_identifier: "mars",
                    title: "Mars",
                    version: 1,
                    created_at: "2026-12-05T09:00:00Z",
                  },
                ]
              : [],
        },
  );
  const { unavailable } = ENGLISH;
  const { itemBank: words } = ITEM_BANK;
  const { host } = showScreen(<ItemBank />);
  await expect.poll(() => host.textContent).toContain("Mars");
  const search = host.querySelector("input");
  if (search === null) {
    throw new Error("the screen has no search");
  }
  await userEvent.fill(search, "Venus");
  await expect.poll(() => host.textContent).toContain(words.noMatch);

  isRefused = true;
  await userEvent.fill(search, "Mars");
  await expect
    .poll(() =>
      [...host.querySelectorAll("[role=alert]")].map(
        ({ textContent }) => textContent,
      ),
    )
    .toEqual([unavailable]);
  expect(host.textContent).not.toContain(words.noMatch);
});

/** platform/staff-interface/questions#Earlier version of a test opened */
test.for([
  [
    "test",
    "tst_1",
    [
      "/item-bank/tst_1/revision",
      "/examinations/new?test=tst_1",
      "/item-bank/tst_1/versions/3/preview",
    ],
    ["/item-bank/tst_1/versions/1/preview"],
  ],
  [
    "stimulus",
    "cnt_1",
    [
      "/item-bank/cnt_1/revision",
      "/item-bank/questions/paste?passage=cnt_1",
      "/item-bank/questions/new?passage=cnt_1",
    ],
    [],
  ],
] as const)(
  "an earlier version of a %s is not offered to be changed or used, which would take the latest",
  async ([kind, id, offered, offeredEarlier]) => {
    answerRequests((path) =>
      path.endsWith("/assembly")
        ? { id, version: 3, qti_identifier: "planets", assembly: { parts: [] } }
        : path.endsWith("/description")
          ? {
              title: "Planets",
              question_kinds: [],
              outcomes: [],
              vendor_extensions: [],
              companion_materials: [],
            }
          : path.startsWith("/v1/passages/")
            ? {
                id,
                version: 1,
                passage: {
                  title: "Planets",
                  language: "en",
                  text: "<p>Mars</p>",
                },
              }
            : {
                id,
                kind,
                qti_identifier: "planets",
                title: "Planets",
                version: 3,
                created_at: "2026-12-05T09:00:00Z",
              },
    );
    const shown = (version: number) =>
      showScreen(
        <ContentScreen
          id={id}
          version={version}
          scopes={["content:read", "content:write", "examinations:write"]}
        />,
      ).host;
    const actions = (host: HTMLElement) =>
      [...host.querySelectorAll("a")]
        .map((link) => link.getAttribute("href") ?? "")
        .filter((to) => /revision|new|paste|preview/.test(to));
    const latest = shown(3);
    await expect.poll(() => actions(latest)).toEqual(offered);
    // Not as the day of version 3, which the API does not give.
    expect(latest.querySelector(".staff-lead")?.textContent).toMatch(
      /version 3 \u00b7 created /,
    );
    expect(latest.querySelectorAll(".staff-versions li")).toHaveLength(3);
    const earlier = shown(1);
    await expect
      .poll(() => earlier.textContent)
      .toContain(ITEM_BANK.itemBank.laterVersion);
    await drawn();
    expect(actions(earlier)).toEqual(offeredEarlier);
  },
);

/** platform/staff-interface/questions#Test with a question written for another system */
test("a test that no examination can be published with is offered to none, nor for preview", async () => {
  answerRequests((path) =>
    path.endsWith("/description")
      ? {
          title: "Planets",
          question_kinds: ["choice"],
          outcomes: [],
          vendor_extensions: [
            {
              kind: "qti-custom-interaction",
              title: "Map",
              line: 6,
              column: 5,
            },
          ],
        }
      : path === "/v1/tests/tst_1/questions"
        ? refused(409, "questions_not_exchangeable")
        : path.startsWith("/v1/tests/")
          ? refused(409, "test_not_assembled")
          : {
              id: "tst_1",
              kind: "test",
              qti_identifier: "planets",
              title: "Planets",
              version: 1,
              created_at: "2026-12-05T09:00:00Z",
            },
  );
  const { host } = showScreen(
    <ContentScreen
      id="tst_1"
      scopes={["content:read", "content:write", "examinations:write"]}
    />,
  );
  await expect
    .poll(() => host.textContent)
    .toContain(ENGLISH.problems.questions_not_exchangeable);
  expect(host.textContent).toContain("A question at line 6, column 5 in “Map”");
  expect(host.textContent).not.toContain(ITEM_BANK.itemBank.useInExamination);
  expect(host.textContent).not.toContain(ITEM_BANK.itemBank.preview);
});

/** platform/staff-interface/tests#Question set whose last change was cut off */
test("the page of a question set whose last change was cut off says so and leads to changing it again", async () => {
  answerRequests((path) =>
    path.startsWith("/v1/question-sets/")
      ? refused(404, "not_found")
      : path.endsWith("/description")
        ? {
            title: "Ratios",
            vendor_extensions: [],
            question_kinds: [],
            outcomes: [],
          }
        : path === "/v1/content/sec_1"
          ? {
              id: "sec_1",
              kind: "section",
              title: "Ratios",
              qti_identifier: "ratios",
              version: 2,
              created_at: "2026-12-05T09:00:00Z",
            }
          : { data: [] },
  );
  const { host } = showScreen(
    <ContentScreen id="sec_1" scopes={["content:read", "content:write"]} />,
  );
  await expect
    .poll(() => host.textContent)
    .toContain(ITEM_BANK.questionSet.isCutOff);
  expect(
    host.querySelector("a[href='/item-bank/sec_1/revision']"),
  ).not.toBeNull();
});

test("the page of a section that is no question set offers to delete it", async () => {
  answerRequests((path) =>
    path.startsWith("/v1/question-sets/")
      ? refused(409, "not_a_question_set")
      : path.endsWith("/description")
        ? {
            title: "Ratios",
            vendor_extensions: [],
            question_kinds: [],
            outcomes: [],
          }
        : {
            id: "sec_1",
            kind: "section",
            title: "Ratios",
            qti_identifier: "ratios",
            version: 1,
            created_at: "2026-12-05T09:00:00Z",
          },
  );
  const { host } = showScreen(
    <ContentScreen id="sec_1" scopes={["content:read", "content:write"]} />,
  );
  await expect.poll(() => host.querySelector("h1")?.textContent).toBe("Ratios");
  press(buttonOf(host, ENGLISH.more));
  await drawn();
  expect(buttonOf(document.body, ITEM_BANK.itemBank.delete)).toBeDefined();
});

/** platform/staff-interface/loading#Slow or lost connection */
test.for(["test", "section"] as const)(
  "the page of a %s whose questions are not read says why, and names them once they are asked for again",
  async (kind) => {
    const listed = (id: string, title: string) => ({
      id,
      kind: id.startsWith("itm") ? "item" : kind,
      title,
      qti_identifier: id,
      version: 1,
      created_at: "2026-12-05T09:00:00Z",
    });
    const items = [{ item: "itm_1" }];
    let isBusy = true;
    answerRequests((path) => {
      if (path.endsWith("/description")) {
        return {
          title: "Planets",
          vendor_extensions: [],
          question_kinds: [],
          outcomes: [],
        };
      }
      if (path === "/v1/content/any_1") {
        return listed("any_1", "Planets");
      }
      if (path === "/v1/tests/any_1/assembly") {
        return {
          id: "any_1",
          version: 1,
          assembly: {
            title: "Planets",
            parts: [{ title: "Mars", sections: [{ title: "Mars", items }] }],
          },
        };
      }
      if (path.startsWith("/v1/question-sets/any_1?")) {
        return {
          id: "any_1",
          version: 1,
          question_set: { title: "Planets", items, shuffle: false },
        };
      }
      if (path === "/v1/content?ids=itm_1") {
        return isBusy
          ? refused(503, "temporarily_unavailable")
          : { data: [listed("itm_1", "The red planet")] };
      }
      return path.includes("/items")
        ? refused(503, "temporarily_unavailable")
        : { data: [] };
    });
    const { host } = showScreen(
      <>
        <ContentScreen id="any_1" scopes={["content:read", "content:write"]} />
        <ReadsOfScreen />
      </>,
    );
    await expect
      .poll(() => host.textContent)
      .toContain(ENGLISH.problems.temporarily_unavailable);
    isBusy = false;
    press(buttonOf(host, ENGLISH.retry));
    await expect
      .poll(() =>
        [...host.querySelectorAll("a")].map(({ textContent }) => textContent),
      )
      .toContain("The red planet");
  },
);
