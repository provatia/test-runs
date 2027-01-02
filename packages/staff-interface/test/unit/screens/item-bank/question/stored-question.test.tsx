/** The page of a question the item bank holds, and its change. */
import "@provatia/tokens/tokens.css";

import type { AnnulmentOfQuestion, Scope } from "@provatia/platform-client";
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
  linkTo,
  notEditable,
  press,
  refused,
  settle,
  shownButton,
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

/** platform/staff-interface/questions#Topic taken off a question */
test("a change that empties the topic files the question under none", async () => {
  let filed: unknown;
  contentPage(1, (path, body) => {
    if (path === "/v1/questions/itm_2/versions") {
      return Response.json(stored(2), { status: 201 });
    }
    if (path === "/v1/content/itm_2" && body !== undefined) {
      filed = JSON.parse(body);
      return {};
    }
    return path.startsWith("/v1/questions/itm_2")
      ? stored(1)
      : path === "/v1/content/itm_2"
        ? { ...RED, topic: "Planets" }
        : undefined;
  });
  const { host, labelled } = await open("/item-bank/itm_2/revision");
  await expect.poll(() => host.querySelector("[role=textbox]")).not.toBeNull();
  await userEvent.clear(labelled(COMMON.content.topic));
  press(buttonOf(host, ENGLISH.saveChange));
  await expect.poll(() => filed).toEqual({ topic: null });
});

test("the preview of a change names the question and the version it changes", async () => {
  let previewed: unknown;
  contentPage(1, (path, body) => {
    if (path === "/v1/previews") {
      previewed = JSON.parse(body ?? "");
      return refused(503, "kernel_unavailable");
    }
    return path.startsWith("/v1/questions/itm_2") ? stored(1) : undefined;
  });
  const { host, labelled } = await open("/item-bank/itm_2/revision");
  await expect.poll(() => host.querySelector("[role=textbox]")).not.toBeNull();
  await userEvent.click(labelled(ENGLISH.isRight(2)));
  press(buttonOf(host, ENGLISH.preview));
  await expect.poll(() => previewed).toBeDefined();
  expect(previewed).toEqual({
    item: "itm_2",
    change: { ...stored(1).question, right: "B", version: 1 },
  });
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

/**
 * platform/staff-interface/questions#Listening ticked by mistake
 * platform/staff-interface/questions#Picture put before another
 */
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
  const decorates = labelled(TEXT_EDITOR.decorates(1, 1));
  await userEvent.click(decorates);
  expect(labelled(TEXT_EDITOR.describe(1, 1)).value).toBe("");
  await userEvent.click(decorates);
  expect(labelled(TEXT_EDITOR.describe(1, 1)).value).toBe("Venus");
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
      host.querySelector(
        "[id^=question-judged-], [id^=question-gap-], [id^=question-marked-]",
      ),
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

/** Two options in Arabic, "sun" and "moon". */
const ARABIC = [
  { id: "A", text: "\u0634\u0645\u0633" },
  { id: "B", text: "\u0642\u0645\u0631" },
] as const;

/** platform/staff-interface/questions#Rows of an Arabic question */
test("what an Arabic question says is Arabic where it names a row of the interface, and the rest of the row is not", async () => {
  const [{ text: sun }, { text: moon }] = ARABIC;
  const inArabic = (row: Element | null | undefined) =>
    [...(row?.querySelectorAll("[lang=ar][dir=rtl]") ?? [])].map(
      ({ textContent }) => textContent,
    );
  const host = await openChangeOf({
    kind: "gaps",
    language: "ar",
    text: `<p><span id="g1"></span> <span data-catalog-idref="h1">${moon}</span></p>`,
    help: [{ id: "h1", explanation: moon }],
    filled: "from_bank",
    bank: ARABIC,
    gaps: [{ id: "g1", right: "A" }],
    points: 1,
  });
  const summary = (within: string) =>
    host.querySelector(`[id^=question-${within}-] summary`);
  await expect.poll(() => summary("help")).not.toBeNull();
  expect(summary("gap")?.textContent).toContain(`1 \u00b7 ${sun}`);
  expect(inArabic(summary("gap"))).toEqual([sun]);
  expect(inArabic(summary("help"))).toEqual([moon]);
  const order = [...host.querySelectorAll("details")].find(({ textContent }) =>
    textContent.startsWith(ENGLISH.shownWords),
  );
  expect(inArabic(order)).toEqual([sun, moon, sun, moon]);
});

/** platform/staff-interface/questions#Menu of Arabic words */
test.for([
  [
    "in the menu of a gap, but the choice of none",
    "option",
    {
      kind: "gaps",
      text: '<p><span id="g1"></span></p>',
      filled: "from_bank",
      bank: ARABIC,
      gaps: [{ id: "g1", right: "A" }],
    },
  ],
  [
    "beside the buttons of a statement",
    "[role=radiogroup] span",
    {
      kind: "statements",
      text: "<p>1</p>",
      columns: ARABIC,
      statements: [{ id: "S1", text: "2", right: ["A"] }],
    },
  ],
] as const)(
  "the words of an Arabic question state its language %s",
  async ([, choice, asked]) => {
    const host = await openChangeOf({ language: "ar", points: 1, ...asked });
    const stated = () =>
      [...host.querySelectorAll(`${choice}[lang=ar][dir=rtl]`)].map(
        ({ textContent }) => textContent,
      );
    await expect.poll(stated).toEqual(ARABIC.map(({ text }) => text));
  },
);

test("a word that an Arabic question marks names its check box in Arabic", async () => {
  const word = "\u0642\u0645\u0631";
  await openChangeOf({
    kind: "words",
    language: "ar",
    text: `<p><span id="w1">${word}</span></p>`,
    right: ["w1"],
    points: 1,
  });
  const named = page.getByRole("checkbox", { name: `1 \u00b7 ${word}` });
  await expect.element(named).toBeChecked();
  const said = named.element().parentElement?.querySelector("[lang=ar]");
  expect(said?.textContent).toBe(word);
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

/**
 * platform/questions#Option replaced
 * platform/questions#Option removed in one version, and another added in the next
 */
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
    "a column",
    {
      kind: "statements",
      columns: COLUMNS,
      statements: [{ ...STATEMENT, right: ["B"] }],
    },
    ENGLISH.column,
    ENGLISH.addColumn,
    "columns",
    null,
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
    // The columns stand behind their name.
    for (const closed of host.querySelectorAll("details")) {
      closed.open = true;
    }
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
    // A version before the one that was read may have had any letter.
    expect(added?.id).not.toMatch(/^[A-Z]$/);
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
    annulled: false,
  };
}

/**
 * The page of the question at version 3, held as `held` and `given` say, whose
 * other requests are answered by `further`.
 */
async function openHeld(
  held: readonly unknown[],
  given: readonly unknown[],
  scopes?: readonly Scope[],
  next?: string,
  further: (path: string, body?: string) => unknown = () => undefined,
) {
  contentPage(3, (path, body) =>
    path === "/v1/questions/itm_2?version=3"
      ? stored(3)
      : path === "/v1/content/itm_2/references"
        ? { data: held }
        : path === "/v1/content/itm_2/examinations"
          ? { data: given, next_cursor: next }
          : further(path, body),
  );
  const { host } = await open("/item-bank/itm_2", scopes);
  await expect
    .poll(() => host.textContent)
    .toContain(held.length + given.length === 0 ? "Red planet" : "Planets");
  return host;
}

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
  expect(host.textContent).toContain(
    `${used.reachesExaminations(3)} ${used.withoutRightAnswer}`,
  );
  expect(host.textContent).toContain(
    `${used.holds("2")}. ${used.released}. ${used.started(640)}.`,
  );
  expect(host.textContent).toContain(
    `${used.holds("3")}. ${used.unclosed}. ${used.started(5)}.`,
  );
  const opens = shownMoment("2126-07-01T01:00:00Z", "en");
  expect(host.textContent).toContain(
    `${used.holds("2")}. ${used.opens(opens)}.`,
  );
  const rescoring = (id: string) => `/examinations/${id}/results/rescoring`;
  expect(linkTo(host, rescoring("exm_1"))).toBe(used.rescore);
  expect(
    host
      .querySelector(`a[href="${rescoring("exm_1")}"]`)
      ?.getAttribute("aria-label"),
  ).toBe(used.of(used.rescore, "Planets, June"));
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
  expect(host.textContent).not.toContain(ITEM_BANK.used.withoutRightAnswer);
  expect(host.querySelector('a[href^="/examinations"]')).toBeNull();
  expect(() =>
    buttonOf(host, ITEM_BANK.used.annulOf("Planets, June")),
  ).toThrow();
});

/**
 * The page of the question at version 3 that the examination `given` holds,
 * whose annulment reaches `reached`, or what that answers each time, once its
 * button is pressed; with the requests that rescore, each answered with
 * `answer`.
 */
async function askToAnnul(
  given: ReturnType<typeof examinationOf>,
  reached: object | (() => object),
  answer: () => Response = () => Response.json({}, { status: 202 }),
) {
  const sent: unknown[] = [];
  const listed = [given];
  const host = await openHeld(
    [],
    listed,
    undefined,
    undefined,
    (path, body) => {
      if (path === `/v1/examinations/${given.id}/annulments/itm_2`) {
        return typeof reached === "function" ? reached() : reached;
      }
      if (path === `/v1/examinations/${given.id}/rescoring`) {
        sent.push(JSON.parse(body ?? ""));
        const answered = answer();
        if (answered.ok) {
          listed[0] = { ...given, annulled: true };
        }
        return answered;
      }
      return path === "/v1/attempts/att_2/result"
        ? { name: "Rina Halim" }
        : undefined;
    },
  );
  press(await shownButton(host, ITEM_BANK.used.annulOf(given.title)));
  const dialog = page.getByRole("alertdialog");
  await expect.element(dialog).toBeVisible();
  settle();
  return { host, dialog, sent };
}

/** platform/staff-interface/questions#Two right answers found in a released examination */
test("everyone gets the points of a question once it is said how many get how many, and why is entered", async () => {
  const { used } = ITEM_BANK;
  const { host, dialog, sent } = await askToAnnul(
    examinationOf("exm_1", "Planets, June", [2, 640, 640]),
    { candidates: 640, still_writing: 0, maximum: 5 },
  );
  await expect
    .element(dialog)
    .toHaveAccessibleName("Give everyone 5 points in “Planets, June”?");
  await expect
    .element(dialog)
    .toHaveAccessibleDescription(
      `${used.annulment.reaches} ${used.annulment.released}`,
    );
  expect(document.activeElement?.textContent).toBe(COMMON.cancel);

  await userEvent.fill(
    dialog.getByRole("textbox", { name: used.annulment.reason }),
    "B and C are both right",
  );
  await userEvent.click(
    dialog.getByRole("button", { name: "Give 5 points to 640 people" }),
  );

  await expect.poll(() => host.textContent).toContain(used.annulled);
  expect(sent).toEqual([
    { item: "itm_2", annulled: true, reason: "B and C are both right" },
  ]);
  expect(host.textContent).toContain(used.annulment.done("Planets, June"));
  await expect.element(dialog).not.toBeInTheDocument();
  expect(document.activeElement?.tagName).toBe("H1");
  expect(() => buttonOf(host, used.annulOf("Planets, June"))).toThrow();
  expect(linkTo(host, "/examinations/exm_1/results/rescoring")).toBe(
    used.rescore,
  );
});

/**
 * platform/staff-interface/questions#Points given while people still write
 * platform/staff-interface/questions#Reason left empty
 */
test("points given while people still write say so, and without a reason nothing is given", async () => {
  const { annulment } = ITEM_BANK.used;
  const { host, dialog, sent } = await askToAnnul(
    {
      ...examinationOf("exm_1", "Planets, June", [3, 30, 0]),
      state: "published",
    },
    { candidates: 30, still_writing: 2, maximum: 5 },
    () => refused(422, "invalid_request", ["/reason"]),
  );
  await expect
    .element(dialog)
    .toHaveAccessibleDescription(
      `${annulment.reaches} ${annulment.stillWriting(2)} ${annulment.keepsQuestion}`,
    );

  await userEvent.click(
    dialog.getByRole("button", { name: "Give 5 points to 30 people" }),
  );

  await expect
    .poll(() => dialog.element().textContent)
    .toContain(annulment.rules["/reason"]);
  expect(document.activeElement).toBe(
    dialog.getByRole("textbox", { name: annulment.reason }).element(),
  );
  expect(sent).toHaveLength(1);
  expect(host.textContent).not.toContain(ITEM_BANK.used.annulled);
});

/** platform/staff-interface/examinations#Rescored while an interview is taken back */
test("points refused for a released result that lacks a score lead to it by name", async () => {
  const { host, dialog } = await askToAnnul(
    examinationOf("exm_1", "Planets, June", [3, 640, 640]),
    { candidates: 640, still_writing: 0, maximum: 5 },
    () => refused(409, "source_missing", [], ["att_2"]),
  );
  await userEvent.fill(
    dialog.getByRole("textbox", { name: ITEM_BANK.used.annulment.reason }),
    "B and C are both right",
  );
  await userEvent.click(
    dialog.getByRole("button", { name: "Give 5 points to 640 people" }),
  );
  await expect
    .poll(() => linkTo(dialog.element(), "/examinations/exm_1/results/att_2"))
    .toBe("The result of Rina Halim");
  expect(dialog.element().textContent).toContain(
    COMMON.problems.source_missing,
  );
  expect(host.textContent).not.toContain(ITEM_BANK.used.annulled);
});

/** platform/staff-interface/results#Ability from before a corrected key */
test("points given in an adaptive test say beforehand that a score of its engine stays", async () => {
  const { annulment } = ITEM_BANK.used;
  const { dialog } = await askToAnnul(
    examinationOf("exm_1", "Planets, June", [2, 640, 640]),
    {
      candidates: 640,
      still_writing: 0,
      maximum: 5,
      leaves_engine_score: true,
      compares_candidates: false,
    },
  );
  await expect
    .element(dialog)
    .toHaveAccessibleDescription(
      `${annulment.reaches} ${annulment.released} ${annulment.leavesEngineScore}`,
    );
});

/** platform/staff-interface/questions#Points given where candidates are compared */
test("points given where candidates are compared say beforehand who can fall", async () => {
  const { annulment } = ITEM_BANK.used;
  const { dialog } = await askToAnnul(
    examinationOf("exm_1", "Planets, June", [2, 640, 0]),
    {
      candidates: 640,
      still_writing: 0,
      maximum: 5,
      leaves_engine_score: false,
      compares_candidates: true,
    },
  );
  await expect
    .element(dialog)
    .toHaveAccessibleDescription(
      `${annulment.reaches} ${annulment.comparesCandidates}`,
    );
});

/** platform/staff-interface/questions#Points given by a colleague meanwhile */
test("points that a colleague gave first are said to be given, and the page shows it", async () => {
  const { used } = ITEM_BANK;
  const reached: AnnulmentOfQuestion = {
    candidates: 640,
    still_writing: 0,
    maximum: 5,
    leaves_engine_score: false,
    compares_candidates: false,
  };
  const given = examinationOf("exm_1", "Planets, June", [2, 640, 640]);
  const { host, dialog } = await askToAnnul(given, reached, () => {
    Object.assign(given, { annulled: true });
    Object.assign(reached, { refusal: "annulled" });
    return refused(422, "invalid_request", ["/item"]);
  });
  await userEvent.fill(
    dialog.getByRole("textbox", { name: used.annulment.reason }),
    "B and C are both right",
  );
  await userEvent.click(
    dialog.getByRole("button", { name: "Give 5 points to 640 people" }),
  );

  await expect
    .poll(() => host.textContent)
    .toContain(used.annulment.doneBefore("Planets, June"));
  await expect.poll(() => host.textContent).toContain(used.annulled);
  await expect.element(dialog).not.toBeInTheDocument();
  expect(document.activeElement?.tagName).toBe("H1");
});

/** platform/staff-interface/actions#Question rescored while points for everyone are asked about */
test("points of a question that a colleague rescored with since are given only once that is told, with all that it changed", async () => {
  const { used } = ITEM_BANK;
  const given = examinationOf("exm_1", "Planets, June", [2, 640, 0]);
  const reached = {
    candidates: 640,
    still_writing: 0,
    maximum: 5,
    leaves_engine_score: false,
    compares_candidates: false,
  };
  const { host, dialog, sent } = await askToAnnul(given, reached);
  const reason = dialog.getByRole("textbox", { name: used.annulment.reason });
  await userEvent.fill(reason, "The key was wrong");
  const give = (named: string) => dialog.getByRole("button", { name: named });
  Object.assign(given, { versions: [3], released: 1 });
  Object.assign(reached, { candidates: 641, still_writing: 1, maximum: 2 });
  await userEvent.click(give("Give 5 points to 640 people"));

  await expect
    .poll(() => dialog.element().querySelector("[role=alert]")?.textContent)
    .toBe(COMMON.changedSince);
  await expect
    .element(dialog)
    .toHaveAccessibleName("Give everyone 2 points in “Planets, June”?");
  await expect
    .element(dialog)
    .toHaveAccessibleDescription(
      [
        used.annulment.scoredNow("3"),
        used.annulment.reaches,
        used.annulment.released,
        used.annulment.stillWriting(1),
        used.annulment.keepsQuestion,
      ].join(" "),
    );
  await expect.element(reason).toHaveValue("The key was wrong");
  expect(sent).toEqual([]);
  expect(host.textContent).toContain(used.holds("3"));
  await userEvent.click(give("Give 2 points to 641 people"));
  await expect.poll(() => sent).toHaveLength(1);
});

/** Whom points of 5 reach, as the platform says, or that it is too busy to. */
function reachedUntilBusy() {
  const reached = {
    candidates: 640,
    still_writing: 0,
    maximum: 5,
    leaves_engine_score: false,
    compares_candidates: false,
  };
  let isBusy = false;
  return {
    reached,
    setBusy: (is: boolean) => {
      isBusy = is;
    },
    answer: () => (isBusy ? refused(503, "temporarily_unavailable") : reached),
  };
}

test("points that a colleague changed are asked about with what was read as they were confirmed, though nothing more can be read", async () => {
  const { used } = ITEM_BANK;
  const { reached, setBusy, answer } = reachedUntilBusy();
  let read = 0;
  const { dialog, sent } = await askToAnnul(
    examinationOf("exm_1", "Planets, June", [3, 640, 640]),
    () => {
      read += 1;
      setBusy(read > 2);
      return answer();
    },
  );
  const reason = dialog.getByRole("textbox", { name: used.annulment.reason });
  await userEvent.fill(reason, "The key was wrong");
  Object.assign(reached, { maximum: 2 });
  await userEvent.click(
    dialog.getByRole("button", { name: "Give 5 points to 640 people" }),
  );

  await expect
    .poll(() => dialog.element().querySelector("[role=alert]")?.textContent)
    .toBe(COMMON.changedSince);
  await expect
    .element(dialog)
    .toHaveAccessibleName("Give everyone 2 points in “Planets, June”?");
  await expect.element(reason).toHaveValue("The key was wrong");
  expect(sent).toEqual([]);
});

/** platform/staff-interface/actions#Points for everyone refused while the platform is unavailable */
test.for([
  [
    "the question",
    () => refused(422, "invalid_request", ["/item"]),
    COMMON.problems.temporarily_unavailable,
  ],
  [
    "a result that lacks a score",
    () => refused(409, "source_missing"),
    COMMON.problems.source_missing,
  ],
] as const)(
  "the reason for points refused for %s is kept where whom they reach cannot be read again",
  async ([, refusal, says]) => {
    const { used } = ITEM_BANK;
    const { setBusy, answer } = reachedUntilBusy();
    let isRefused = true;
    const { host, dialog, sent } = await askToAnnul(
      examinationOf("exm_1", "Planets, June", [3, 640, 640]),
      answer,
      () => {
        setBusy(isRefused);
        return isRefused ? refusal() : Response.json({}, { status: 202 });
      },
    );
    const reason = dialog.getByRole("textbox", { name: used.annulment.reason });
    await userEvent.fill(reason, "B and C are both right");
    const give = dialog.getByRole("button", {
      name: "Give 5 points to 640 people",
    });
    await userEvent.click(give);

    await expect.poll(() => dialog.element().textContent).toContain(says);
    await expect.element(reason).toHaveValue("B and C are both right");
    setBusy(false);
    isRefused = false;
    settle();
    await userEvent.click(give);
    await expect.poll(() => host.textContent).toContain(used.annulled);
    expect(sent).toHaveLength(2);
  },
);

/** What a colleague may change alone, each told before points are given. */
test.for([
  ["the points", { maximum: 2 }, {}],
  ["what an engine scored", { leaves_engine_score: true }, {}],
  ["what compares candidates", { compares_candidates: true }, {}],
  ["the release", {}, { released: 1 }],
] as const)(
  "points for everyone wait until a change of %s is told",
  async ([, ofReached, ofGiven]) => {
    const { used } = ITEM_BANK;
    const given = examinationOf("exm_1", "Planets, June", [3, 640, 0]);
    const reached = {
      candidates: 640,
      still_writing: 0,
      maximum: 5,
      leaves_engine_score: false,
      compares_candidates: false,
    };
    const { dialog, sent } = await askToAnnul(given, reached);
    await userEvent.fill(
      dialog.getByRole("textbox", { name: used.annulment.reason }),
      "The key was wrong",
    );
    Object.assign(reached, ofReached);
    Object.assign(given, ofGiven);
    await userEvent.click(dialog.getByRole("button", { name: /^Give/ }));

    await expect
      .poll(() => dialog.element().querySelector("[role=alert]")?.textContent)
      .toBe(COMMON.changedSince);
    expect(sent).toEqual([]);
  },
);

/** platform/staff-interface/actions#Points for everyone while people begin and end */
test("points for everyone are given though others have begun and ended since they were asked about", async () => {
  const { used } = ITEM_BANK;
  const reached = {
    candidates: 28,
    still_writing: 2,
    maximum: 5,
    leaves_engine_score: false,
    compares_candidates: false,
  };
  const { dialog, sent } = await askToAnnul(
    examinationOf("exm_1", "Planets, June", [3, 28, 0]),
    reached,
  );
  await userEvent.fill(
    dialog.getByRole("textbox", { name: used.annulment.reason }),
    "B and C are both right",
  );
  Object.assign(reached, { candidates: 30, still_writing: 1 });
  await userEvent.click(
    dialog.getByRole("button", { name: "Give 5 points to 28 people" }),
  );
  await expect.poll(() => sent).toHaveLength(1);
});

/** platform/staff-interface/questions#Question that a marker scores */
test.for([
  ["marked", "/examinations/exm_1/results"],
  ["no_highest_score", undefined],
] as const)(
  "a question whose points cannot be given for the reason %s says what to do instead",
  async ([refusal, leadsTo]) => {
    const { refusals } = ITEM_BANK.used.annulment;
    const { dialog, sent } = await askToAnnul(
      examinationOf("exm_1", "Planets, June", [2, 640, 640]),
      { candidates: 640, still_writing: 0, refusal },
    );
    await expect.element(dialog).toHaveAccessibleName(refusals[refusal].title);
    expect(dialog.element().textContent).toContain(refusals[refusal].remedy);
    expect(dialog.element().querySelector("a")?.getAttribute("href")).toBe(
      leadsTo,
    );
    expect(sent).toEqual([]);
  },
);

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

/** platform/staff-interface/questions#Question that tests listening opened */
test.each([
  [{ tests_listening: true }, true],
  [{ transcript: "A pendulum swings." }, false],
])(
  "the page of a question whose sound states %o says that nothing stands for it: %s",
  async (stands, isTold) => {
    contentPage(1, (path) =>
      path === "/v1/questions/itm_2?version=1"
        ? {
            ...stored(1),
            question: {
              ...stored(1).question,
              text: '<audio src="a.mp3"></audio><p>What do you hear?</p>',
              sounds: [{ file: "a.mp3", ...stands }],
            },
          }
        : path === "/v1/content/itm_2/versions/1"
          ? new Response(
              '<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="red" title="Red planet" adaptive="false" time-dependent="false"><qti-item-body><p>What do you hear?</p></qti-item-body></qti-assessment-item>',
            )
          : undefined,
    );
    const { host } = await open("/item-bank/itm_2");
    await expect.element(page.getByText("What do you hear?")).toBeVisible();
    expect(
      host.textContent.includes(ITEM_BANK.contentPage.testsListening),
    ).toBe(isTold);
  },
);
