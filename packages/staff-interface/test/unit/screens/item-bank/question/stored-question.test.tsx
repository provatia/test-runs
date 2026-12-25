/** The page of a question the item bank holds, and its change. */
import { ENGLISH as PLAYER } from "@provatia/player-components/locales";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ENGLISH as COMMON } from "../../../../../src/locales/english.ts";
import { ENGLISH as ITEM_BANK } from "../../../../../src/locales/item-bank/english.ts";
import { ENGLISH } from "../../../../../src/locales/question/english.ts";
import {
  buttonOf,
  drawn,
  keptDrafts,
  notEditable,
  press,
} from "../../../../support.tsx";
import { contentPage, open, RED, stored } from "./support.tsx";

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

/** platform/staff-interface/questions#Wrong key found after an examination */
test("the page of a question names the tests that keep an earlier version of it, and leads to changing each and to rescoring its examinations", async () => {
  const planets = {
    id: "tst_1",
    kind: "test",
    title: "Planets",
    version: 1,
    referenced_versions: [2],
    examinations: 1,
  };
  contentPage(3, (path) =>
    path === "/v1/questions/itm_2?version=3"
      ? stored(3)
      : path === "/v1/content/itm_2/references"
        ? { data: [planets] }
        : path === "/v1/examinations?test=tst_1"
          ? { data: [{ id: "exm_1", title: "Planets, June" }] }
          : undefined,
  );
  const { host } = await open("/item-bank/itm_2");
  await expect.poll(() => host.textContent).toContain("Planets");
  const { used } = ITEM_BANK;
  expect(host.textContent).toContain(used.reached);
  expect(host.textContent).toContain(
    `${used.keeps("2")} \u00b7 ${used.examinations(1)}`,
  );
  expect(
    host.querySelector('a[href="/item-bank/tst_1/revision"]')?.textContent,
  ).toBe(used.changeTest);
  await expect.poll(() => host.textContent).toContain("Planets, June");
  expect(
    host.querySelector(
      'a[href="/examinations/exm_1/results/rescoring?item=itm_2"]',
    )?.textContent,
  ).toBe("Planets, June");
});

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
