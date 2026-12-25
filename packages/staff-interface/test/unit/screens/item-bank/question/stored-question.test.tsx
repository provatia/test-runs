/** The page of a question the item bank holds, and its change. */
import type { Scope } from "@provatia/platform-client";
import { ENGLISH as PLAYER } from "@provatia/player-components/locales";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ENGLISH as COMMON } from "../../../../../src/locales/english.ts";
import { ENGLISH as ITEM_BANK } from "../../../../../src/locales/item-bank/english.ts";
import { ENGLISH } from "../../../../../src/locales/question/english.ts";
import { ENGLISH as TEXT_EDITOR } from "../../../../../src/locales/text-editor/english.ts";
import { shownMoment } from "../../../../../src/time/shown.ts";
import {
  buttonOf,
  drawn,
  keptDrafts,
  notEditable,
  press,
} from "../../../../support.tsx";
import { chooseFile, contentPage, open, RED, stored } from "./support.tsx";

test("a change sends the question whole with the version it was read in, and what the screen shows no field for", async () => {
  let sent: unknown;
  contentPage(1, (path, body) => {
    if (path === "/v1/questions/itm_2/versions") {
      sent = JSON.parse(body ?? "");
      return Response.json(stored(2), { status: 201 });
    }
    return path.startsWith("/v1/questions/itm_2") ? stored(1) : undefined;
  });
  const { host, labelled } = await open("/item-bank/itm_2/revision");
  await expect.poll(() => host.querySelector("[role=textbox]")).not.toBeNull();
  await userEvent.click(labelled(ENGLISH.isRight(2)));
  /** platform/staff-interface/actions#Change of a question */
  await drawn();
  expect(keptDrafts()).toEqual([]);
  press(buttonOf(host, ENGLISH.saveChange));
  await expect.poll(() => sent).toBeDefined();
  expect(sent).toEqual({ ...stored(1).question, right: "B", version: 1 });
  await expect
    .poll(() => window.location.pathname + window.location.search)
    .toBe("/item-bank/itm_2");
  await expect
    .poll(() => host.querySelector(".staff-lead")?.textContent)
    .toContain(COMMON.content.questionKinds.choice);
});

/** platform/staff-interface/questions#Variant with another right answer */
test("another like a question starts as that one stands, outlives the browser, and is stored as a new one filed under its topic", async () => {
  const sent: (readonly [string, unknown])[] = [];
  contentPage(1, (path, body) => {
    if (body !== undefined) {
      sent.push([path, JSON.parse(body)]);
      return path === "/v1/questions"
        ? Response.json({ ...stored(1), id: "itm_3" }, { status: 201 })
        : {};
    }
    return path.startsWith("/v1/questions/itm_")
      ? { ...stored(1), passage: "stm_1" }
      : path === "/v1/content/itm_2"
        ? { ...RED, topic: "Planets" }
        : undefined;
  });
  const { host: page } = await open("/item-bank/itm_2");
  await expect.poll(() => page.textContent).toContain(ITEM_BANK.used.heading);
  press(buttonOf(page, COMMON.more));
  const make = () =>
    [...page.querySelectorAll("a")].find(
      ({ textContent }) => textContent === ITEM_BANK.contentPage.makeLike,
    );
  await expect.poll(make).toBeDefined();
  const address = make()?.getAttribute("href") ?? "";
  const first = await open(address);
  await expect
    .poll(() => first.host.querySelector("[role=textbox]"))
    .not.toBeNull();
  expect(first.host.querySelector(".staff-lead")?.textContent).toBe(
    ENGLISH.likeness("Red planet"),
  );
  expect(first.options()).toEqual(["Venus", "Mars"]);
  await userEvent.click(first.labelled(ENGLISH.isRight(2)));
  await drawn();

  const { host } = await open(address);
  await expect.poll(() => host.textContent).toContain(COMMON.restored);
  press(buttonOf(host, ENGLISH.save));
  await expect.poll(() => window.location.pathname).toBe("/item-bank/itm_3");
  const asked = { ...stored(1).question, title: undefined };
  expect(sent).toEqual([
    ["/v1/questions", { ...asked, right: "B", passage: "stm_1" }],
    ["/v1/content/itm_3", { topic: "Planets" }],
  ]);
});

/** A picture that shows `shown`, and the formula of twelve and a half. */
const pictureOf = (shown: string) => `<img src="p.png" alt="${shown}"/>`;
const TWELVE_AND_A_HALF =
  '<math xmlns="http://www.w3.org/1998/Math/MathML"><semantics><mrow><mn>12</mn><mfrac><mn>1</mn><mn>2</mn></mfrac></mrow><annotation encoding="application/x-tex">12\\frac{1}{2}</annotation></semantics></math>';

/** platform/staff-interface/questions#Picture put before another */
test("what a picture shows is asked of the one just inserted, in the direction of its text, wherever it comes to stand", async () => {
  const { question } = stored(1);
  contentPage(1, (path) =>
    path.startsWith("/v1/questions/itm_2")
      ? {
          ...stored(1),
          question: {
            ...question,
            language: "ar",
            text: '<p>Which one is <img src="a.png" alt="Venus"/> there?</p>',
          },
        }
      : path.startsWith("/v1/question-files?")
        ? { root: "root_2", path: "file-1.png" }
        : undefined,
  );
  const { host, labelled, textOf } = await open("/item-bank/itm_2/revision");
  await expect.poll(() => host.querySelector("[role=textbox]")).not.toBeNull();
  const text = textOf(ENGLISH.text);
  text.focus();
  getSelection()?.collapse(text.querySelector("p")?.firstChild ?? null, 5);
  await drawn();
  chooseFile(host.querySelector("#question-text"), "mars.png");
  await expect.poll(() => text.querySelectorAll("img[src]")).toHaveLength(2);
  const asked = labelled(TEXT_EDITOR.describe(2, 2));
  expect(document.activeElement).toBe(asked);
  expect(asked.value).toBe("");
  expect(asked.dir).toBe("rtl");
});

/** Opens the change of `question`, with all that it folds away. */
async function openChangeOf(question: object): Promise<HTMLElement> {
  contentPage(1, (path) =>
    path.startsWith("/v1/questions/itm_2")
      ? { ...stored(1), question }
      : undefined,
  );
  const { host } = await open("/item-bank/itm_2/revision");
  // The fields of these kinds load once a question is of one.
  await expect
    .poll(() =>
      host.querySelector("[id^=question-judged-], [id^=question-gap-]"),
    )
    .not.toBeNull();
  for (const details of host.querySelectorAll("details")) {
    details.open = true;
  }
  await drawn();
  return host;
}

/** platform/staff-interface/questions#Columns that are a picture and a formula */
test("the answers of a statement are named by what their columns show", async () => {
  await openChangeOf({
    kind: "statements",
    language: "en",
    text: "<p>Which?</p>",
    columns: [
      { id: "A", text: pictureOf("The sun") },
      { id: "B", text: TWELVE_AND_A_HALF },
    ],
    statements: [{ id: "S1", text: "Hot", right: ["A"] }],
    points: 1,
  });
  for (const name of ["The sun", "12 1/2"]) {
    await expect
      .element(page.getByRole("radio", { name, exact: true }))
      .toBeInTheDocument();
  }
});

test("the words of a bank are chosen and put in order by what they show", async () => {
  const host = await openChangeOf({
    kind: "gaps",
    language: "en",
    text: '<p>The <span id="g1"></span> shines.</p>',
    filled: "from_bank",
    bank: [
      { id: "A", text: pictureOf("The sun") },
      { id: "B", text: pictureOf("The moon") },
    ],
    gaps: [{ id: "g1", right: "A" }],
    points: 1,
  });
  expect(host.textContent).toContain("1 \u00b7 The sun");
  await expect
    .element(page.getByRole("option", { name: "The moon", exact: true }))
    .toBeInTheDocument();
  expect(buttonOf(host, COMMON.order.moveDown("The sun"))).toBeDefined();
});

/** platform/staff-interface/questions#Order chosen by the author */
test("the order an author gives the list of a gap is saved, and stays as another choice is added", async () => {
  let sent: unknown;
  const question = {
    kind: "gaps",
    language: "en",
    text: '<p>Mars <span id="g1"></span> red.</p>',
    filled: "from_list",
    gaps: [
      {
        id: "g1",
        choices: [
          { id: "A", text: "is" },
          { id: "B", text: "are" },
        ],
        right: "A",
      },
    ],
    points: 1,
  };
  contentPage(1, (path, body) => {
    if (path === "/v1/questions/itm_2/versions") {
      sent = JSON.parse(body ?? "");
      return Response.json(stored(2), { status: 201 });
    }
    return path.startsWith("/v1/questions/itm_2")
      ? { ...stored(1), question }
      : undefined;
  });
  const { host, textOf } = await open("/item-bank/itm_2/revision");
  // The fields of a gap load once a question has one.
  const gap = () => host.querySelector("[id^=question-gap-]");
  await expect.poll(gap).not.toBeNull();
  for (const details of host.querySelectorAll("details")) {
    details.open = true;
  }
  expect(host.textContent).toContain(`${ENGLISH.shown}is \u00b7 are`);
  press(buttonOf(host, COMMON.order.moveDown("is")));
  await drawn();
  expect(host.textContent).toContain(`${ENGLISH.shown}are \u00b7 is`);
  press(buttonOf(host, ENGLISH.addColumn));
  await drawn();
  await userEvent.fill(textOf(ENGLISH.column(3)), "were");
  press(buttonOf(host, ENGLISH.saveChange));
  await expect.poll(() => sent).toBeDefined();
  const { gaps } = sent as typeof question;
  const ids = gaps.flatMap(({ choices }) => choices.map(({ id }) => id));
  expect(ids).toHaveLength(3);
  expect(ids.filter((id) => ["A", "B"].includes(id))).toEqual(["B", "A"]);
  await expect.poll(() => window.location.pathname).toBe("/item-bank/itm_2");
});

const COLUMNS = ["Rock", "Gas", "Ice"].map((text, index) => ({
  id: ["A", "B", "C"][index] ?? "",
  text,
}));
const STATEMENT = { id: "S1", text: "Mars" };

/** platform/questions#Number that is not that of the answers */
test("a question of two answers says how many it counts as, and each is one once its author says so", async () => {
  let sent: unknown;
  const { standsFor } = ENGLISH;
  const question = {
    kind: "several_answers",
    language: "en",
    text: "<p>Which are red?</p>",
    options: COLUMNS,
    right: ["A", "C"],
    points: 1,
    questions: 10,
  };
  contentPage(1, (path, body) => {
    if (path === "/v1/questions/itm_2/versions") {
      sent = JSON.parse(body ?? "");
      return Response.json(stored(2), { status: 201 });
    }
    return path.startsWith("/v1/questions/itm_2")
      ? { ...stored(1), question }
      : undefined;
  });
  const { host, labelled } = await open("/item-bank/itm_2/revision");
  await expect.poll(() => host.querySelector("[role=textbox]")).not.toBeNull();
  const row = () =>
    [...host.querySelectorAll("summary")].find((summary) =>
      summary.textContent.startsWith(standsFor.title),
    );
  const said = () => row()?.textContent.slice(standsFor.title.length);
  expect(said()).toBe("10 questions, for 2 answers");
  row()?.click();
  const each = labelled(standsFor.each);
  expect(each.checked).toBe(false);
  expect(row()?.parentElement?.textContent).toContain(standsFor.keeps(10));
  await userEvent.click(each);
  await expect.poll(said).toBe("2 questions");
  await userEvent.click(labelled(ENGLISH.isRight(2)));
  await expect.poll(said).toBe("3 questions");
  press(buttonOf(host, ENGLISH.saveChange));
  await expect.poll(() => sent).toMatchObject({ questions: 3 });
  // The page of what was saved follows, and would be that of the next test.
  await expect.poll(() => window.location.pathname).toBe("/item-bank/itm_2");
});

/** platform/questions#Imported question scored so */
test("a question whose wrong options cost nothing says so, and one more marked right is one more to choose", async () => {
  let sent: unknown;
  const question = {
    kind: "several_answers",
    language: "en",
    text: "<p>Which are red?</p>",
    options: COLUMNS,
    right: ["A", "C"],
    points: 1,
    points_for: "each_right",
    choose: { greatest: 2 },
  };
  contentPage(1, (path, body) => {
    if (path === "/v1/questions/itm_2/versions") {
      sent = JSON.parse(body ?? "");
      return Response.json(stored(2), { status: 201 });
    }
    return path.startsWith("/v1/questions/itm_2")
      ? { ...stored(1), question }
      : undefined;
  });
  const { host, labelled } = await open("/item-bank/itm_2/revision");
  await expect.poll(() => host.querySelector("[role=textbox]")).not.toBeNull();
  const rows = () =>
    [...host.querySelectorAll("summary")].map(({ textContent }) => textContent);
  expect(rows()).toContain(`${ENGLISH.pointsFor}${ENGLISH.forEachRight}`);
  expect(rows()).toContain(`${ENGLISH.choose}${ENGLISH.chosenOfRight}`);
  await userEvent.click(labelled(ENGLISH.isRight(2)));
  press(buttonOf(host, ENGLISH.saveChange));
  await expect
    .poll(() => sent)
    .toMatchObject({
      right: ["A", "B", "C"],
      points_for: "each_right",
      choose: { greatest: 3 },
    });
  // The page of what was saved follows, and would be that of the next test.
  await expect.poll(() => window.location.pathname).toBe("/item-bank/itm_2");
});

/** platform/questions#Option replaced */
test.for<
  [string, object, (number: number) => string, string, string, string | null]
>([
  [
    "an option",
    { kind: "one_answer", options: COLUMNS, right: "B" },
    ENGLISH.option,
    ENGLISH.add,
    "options",
    null,
  ],
  [
    "a statement",
    {
      kind: "statements",
      columns: COLUMNS.slice(0, 2),
      statements: [
        { id: "C", text: "Venus", right: ["A"] },
        { ...STATEMENT, right: ["A"] },
      ],
    },
    ENGLISH.statement,
    ENGLISH.addStatement,
    "statements",
    ENGLISH.judged(2),
  ],
  [
    "a word of a bank",
    {
      kind: "gaps",
      text: '<p>Mars is <span id="g1"></span>.</p>',
      filled: "from_bank",
      bank: COLUMNS,
      gaps: [{ id: "g1", right: "B" }],
    },
    ENGLISH.word,
    ENGLISH.addWord,
    "bank",
    null,
  ],
])(
  "%s that replaces another in a change has a name of its own, by which no earlier response is scored",
  async ([, question, labelOf, addLabel, member, judged]) => {
    let sent: unknown;
    const { language, text, points } = stored(1).question as {
      readonly language: string;
      readonly text: string;
      readonly points: number;
    };
    const read = {
      ...stored(1),
      question: { language, text, points, ...question },
    };
    contentPage(1, (path, body) => {
      if (path === "/v1/questions/itm_2/versions") {
        sent = JSON.parse(body ?? "");
        return Response.json(stored(2), { status: 201 });
      }
      return path.startsWith("/v1/questions/itm_2") ? read : undefined;
    });
    const { host, textOf } = await open("/item-bank/itm_2/revision");
    const last = () => {
      const lines = [1, 2, 3, 4].filter((number) =>
        [...host.querySelectorAll("button")].some(
          ({ ariaLabel }) => ariaLabel === ENGLISH.moreAbout(labelOf(number)),
        ),
      );
      return lines.at(-1) ?? 0;
    };
    await expect.poll(last).toBeGreaterThan(1);
    press(buttonOf(host, ENGLISH.moreAbout(labelOf(1))));
    await drawn();
    press(buttonOf(host, ENGLISH.remove));
    await drawn();
    press(buttonOf(host, addLabel));
    await drawn();
    textOf(labelOf(last())).focus();
    await userEvent.keyboard("Saturn");
    if (judged !== null) {
      const group = page.getByRole("radiogroup", { name: judged });
      const [first] = group.getByRole("radio").elements();
      (first as HTMLInputElement).click();
    }
    press(buttonOf(host, ENGLISH.saveChange));
    await expect.poll(() => sent).toBeDefined();
    const lines = (sent as Record<string, { id: string; text: string }[]>)[
      member
    ];
    const before = (question as Record<string, { id: string }[]>)[member];
    const added = lines?.find((line) => line.text === "Saturn");
    expect(added).toBeDefined();
    expect(before?.map(({ id }) => id)).not.toContain(added?.id);
    // The page of what was saved follows, and would be that of the next test.
    await expect.poll(() => window.location.pathname).toBe("/item-bank/itm_2");
  },
);

/** platform/staff-interface/questions#Imported slider item */
test("the page of a question with a slider says that candidates move one and that it is not changed here, and offers its preview", async () => {
  contentPage(3, (path) =>
    path === "/v1/questions/itm_2?version=3"
      ? notEditable(
          "qti-slider-interaction is nothing a question of the assessment platform holds there",
        )
      : undefined,
  );
  const { host } = await open("/item-bank/itm_2");
  await expect
    .poll(() => host.textContent)
    .toContain(ITEM_BANK.notChanged.reasons.slider);
  expect(host.textContent).toContain(ITEM_BANK.notChanged.works);
  const links = [...host.querySelectorAll("a")].map((link) =>
    link.getAttribute("href"),
  );
  expect(links).toContain("/item-bank/itm_2/versions/3/preview");
  expect(links).not.toContain("/item-bank/itm_2/revision");
});

/** platform/staff-interface/questions#Colleague saved meanwhile */
test("a change saved after a colleague's says which version it is, and leads to theirs", async () => {
  contentPage(3, (path) =>
    path === "/v1/questions/itm_2/versions"
      ? Response.json(stored(3), { status: 201 })
      : path.startsWith("/v1/questions/itm_2")
        ? stored(path.endsWith("?version=3") ? 3 : 1)
        : undefined,
  );
  const { host } = await open("/item-bank/itm_2/revision");
  await expect.poll(() => host.querySelector("[role=textbox]")).not.toBeNull();
  press(buttonOf(host, ENGLISH.saveChange));
  await expect
    .poll(() => host.textContent)
    .toContain(ITEM_BANK.contentPage.savedMeanwhile(3, 2));
  const links = [...host.querySelectorAll("a")].map((link) =>
    link.getAttribute("href"),
  );
  expect(links).toContain("/item-bank/itm_2/versions/2");
});

/** A closed examination of `title` that holds the question at `version`. */
function examinationOf(
  id: string,
  title: string,
  [version, started, released]: readonly [number, number, number],
) {
  return {
    id,
    title,
    state: "closed",
    opens_at: "2026-06-01T01:00:00Z",
    versions: [version],
    started,
    released,
  };
}

/** The page of the question at version 3, held as `held` and `given` say. */
async function openHeld(
  held: readonly unknown[],
  given: readonly unknown[],
  scopes?: readonly Scope[],
  next?: string,
) {
  contentPage(3, (path) =>
    path === "/v1/questions/itm_2?version=3"
      ? stored(3)
      : path === "/v1/content/itm_2/references"
        ? { data: held }
        : path === "/v1/content/itm_2/examinations"
          ? { data: given, next_cursor: next }
          : undefined,
  );
  const { host } = await open("/item-bank/itm_2", scopes);
  await expect
    .poll(() => host.textContent)
    .toContain(held.length + given.length === 0 ? "Red planet" : "Planets");
  return host;
}

/** The text of the link in `host` to `path`, if it holds one. */
const linkTo = (host: Element, path: string) =>
  host.querySelector(`a[href="${path}"]`)?.textContent;

/** platform/staff-interface/questions#Wrong key found after an examination */
test("the page of a question names each examination that holds it, and leads to giving the latest version to those with an earlier one", async () => {
  const { used } = ITEM_BANK;
  const host = await openHeld(
    [
      {
        id: "tst_1",
        kind: "test",
        title: "Planets",
        version: 2,
        referenced_versions: [3],
        examinations: 3,
      },
    ],
    [
      {
        ...examinationOf("exm_3", "Planets, August", [3, 5, 0]),
        state: "published",
      },
      {
        ...examinationOf("exm_2", "Planets, July", [2, 0, 0]),
        state: "published",
        opens_at: "2126-07-01T01:00:00Z",
      },
      examinationOf("exm_1", "Planets, June", [2, 640, 640]),
    ],
  );
  await expect.poll(() => host.textContent).toContain("Planets, June");
  expect(host.textContent).toContain(used.useCorrected);
  expect(host.textContent).toContain(used.reachesExaminations(3));
  expect(host.textContent).toContain(
    `${used.holds("2")}. ${used.released}. ${used.started(640)}.`,
  );
  expect(host.textContent).toContain(
    `${used.holds("3")}. ${used.unclosed}. ${used.started(5)}.`,
  );
  const opens = shownMoment("2126-07-01T01:00:00Z", "en", false);
  expect(host.textContent).toContain(
    `${used.holds("2")}. ${used.opens(opens)}.`,
  );
  const rescoring = (id: string) => `/examinations/${id}/results/rescoring`;
  expect(linkTo(host, rescoring("exm_1"))).toBe(used.rescore);
  expect(linkTo(host, rescoring("exm_2"))).toBe(used.useVersion(3));
  expect(linkTo(host, rescoring("exm_3"))).toBeUndefined();
  expect(linkTo(host, "/examinations/exm_1")).toBe("Planets, June");
  expect(linkTo(host, "/item-bank/tst_1/revision")).toBeUndefined();
});

/** platform/staff-interface/questions#Correction read by its author */
test("an author reads which examinations hold an earlier version, and that an administrator gives them the latest", async () => {
  const host = await openHeld(
    [],
    [examinationOf("exm_1", "Planets, June", [2, 640, 640])],
    ["content:read", "content:write"],
  );
  expect(host.textContent).toContain("Planets, June");
  expect(host.textContent).toContain(ITEM_BANK.used.byAdministrator);
  expect(host.querySelector('a[href^="/examinations"]')).toBeNull();
});

test("a page of examinations that holds none says so, and leads to the next", async () => {
  const host = await openHeld([], [], undefined, "after-previews");
  await expect
    .poll(() => host.textContent)
    .toContain(ITEM_BANK.used.noneOnPage);
  expect(buttonOf(host, COMMON.pages.next)).toMatchObject({ disabled: false });
});

/** platform/staff-interface/questions#Question of a set corrected */
test.for([
  [2, "/item-bank/sec_1/revision", "/item-bank/tst_1/revision"],
  [3, "/item-bank/tst_1/revision", "/item-bank/sec_1/revision"],
] as const)(
  "a test that holds a question through a set at version %s is changed after the set",
  async ([held, offered, withheld]) => {
    const { used } = ITEM_BANK;
    const set = { id: "sec_1", title: "Ratios", referenced_versions: [held] };
    const host = await openHeld(
      [
        { ...set, kind: "section", version: held },
        {
          id: "tst_1",
          kind: "test",
          title: "Planets",
          version: 1,
          referenced_versions: [2],
          through: [set],
          examinations: 0,
        },
      ],
      [],
    );
    expect(host.textContent).toContain(used.reached);
    expect(linkTo(host, offered)).toBe(
      held === 2 ? used.changeSet : used.changeTest,
    );
    expect(linkTo(host, withheld)).toBeUndefined();
    expect(host.textContent.includes(used.setFirst("Ratios"))).toBe(held === 2);
  },
);

test("the page of an essay shows what it asks, and says of no answer that there is none", async () => {
  contentPage(1, (path) =>
    path === "/v1/questions/itm_2?version=1"
      ? {
          ...stored(1),
          question: {
            kind: "essay",
            language: "en",
            title: "Red planet",
            text: "Why is Mars red?",
            points: 1,
          },
        }
      : path === "/v1/content/itm_2/versions/1"
        ? new Response(
            '<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="red" title="Red planet" adaptive="false" time-dependent="false"><qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/><qti-item-body><qti-extended-text-interaction response-identifier="RESPONSE"><qti-prompt>Why is Mars <em>red</em>?</qti-prompt></qti-extended-text-interaction></qti-item-body></qti-assessment-item>',
          )
        : undefined,
  );
  await open("/item-bank/itm_2");
  // The locators of the browser find what stands in a shadow root.
  await expect.element(page.getByText("Why is Mars red?")).toBeVisible();
  await expect
    .element(page.getByText(PLAYER.strings.answer.none))
    .not.toBeInTheDocument();
});
