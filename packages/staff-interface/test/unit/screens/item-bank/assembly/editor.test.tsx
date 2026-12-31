import { pressEnterAt } from "@provatia/browser-testing/keys";
import "@provatia/tokens/tokens.css";
import { expect, onTestFinished, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ReadsOfScreen } from "../../../../../src/api/reads.tsx";
import "../../../../../src/components/components.css";
import { ENGLISH } from "../../../../../src/locales/english.ts";
import { ENGLISH as ITEM_BANK } from "../../../../../src/locales/item-bank/english.ts";
import { ENGLISH as TEXT_EDITOR } from "../../../../../src/locales/text-editor/english.ts";
import {
  changed,
  type Draft,
  type DraftSection,
  newDraft,
  sectionOf,
  sectionOfSet,
} from "../../../../../src/screens/item-bank/assembly/draft.ts";
import { AssemblyEditor } from "../../../../../src/screens/item-bank/assembly/editor.tsx";
import { NewAssembly } from "../../../../../src/screens/item-bank/assembly/screens.tsx";
import "../../../../../src/screens/item-bank/item-bank.css";
import { mathmlOf } from "../../../../../src/screens/item-bank/question/formula/convert.ts";
import type { Contents } from "../../../../../src/screens/item-bank/listed.ts";
import "../../../../../src/staff.css";
import { Toasts } from "../../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  heldAnswer,
  press,
  refused,
  shownButton,
  showScreen,
} from "../../../../support.tsx";

/** The labels a test is given that states none. */
const PROPOSED = ITEM_BANK.assembly.proposed;

/** A draft whose only section holds `count` items and has `settings`. */
function draftOf(count: number, settings: Partial<DraftSection> = {}): Draft {
  const section: DraftSection = {
    ...sectionOf([]),
    items: Array.from({ length: count }, (_, index) => ({
      key: `key-${String(index)}`,
      item: `itm_${String(index)}`,
      version: undefined,
    })),
    ...settings,
  };
  return {
    ...newDraft(PROPOSED, [section]),
    title: "Mars",
    navigation: "linear",
    scale: "points",
  };
}

/**
 * The questions of `draft`, each of `versions` versions, as they are listed
 * with `points`, 1.5 where they are not stated.
 */
function knownOf(
  draft: Draft,
  versions = 1,
  points: readonly number[] = [],
): Contents {
  return new Map(
    draft.sections
      .flatMap(({ items }) => items)
      .map(({ item }, index) => [
        item,
        {
          id: item,
          kind: "item",
          title: `Item ${item}`,
          qti_identifier: item,
          version: versions,
          created_at: "2026-12-05T09:00:00Z",
          points: points[index] ?? 1.5,
        },
      ]),
  );
}

/**
 * Shows the editor of `initial`, whose questions have `versions` versions and
 * `points`, 1.5 each where they are not stated, and whose requests of a test
 * are kept and refused with `errors`.
 */
function showEditor(
  initial: Draft,
  errors: readonly { readonly field: string; readonly detail: string }[],
  versions = 1,
  points: readonly number[] = [],
): { readonly host: HTMLElement; readonly sent: () => unknown } {
  let sent: unknown;
  answerRequests((path, body) => {
    if (path !== "/v1/tests") {
      return { data: [] };
    }
    sent = JSON.parse(body ?? "");
    return Response.json(
      {
        status: 422,
        code: "invalid_request",
        detail: "a field is not valid",
        errors,
      },
      { status: 422, headers: { "Content-Type": "application/problem+json" } },
    );
  });
  const { host } = showScreen(
    <AssemblyEditor
      draftKey={crypto.randomUUID()}
      initial={initial}
      known={knownOf(initial, versions, points)}
      submitLabel={ITEM_BANK.assembly.submitNew}
    />,
  );
  return { host, sent: () => sent };
}

/** The rows of `host` called `label`. */
function rowsOf(host: HTMLElement, label: string): HTMLDetailsElement[] {
  return [...host.querySelectorAll("details")].filter(
    (row) => row.querySelector("summary")?.firstChild?.textContent === label,
  );
}

/** What the rows of `host` called `label` say they hold. */
function saidBy(host: HTMLElement, label: string): (string | undefined)[] {
  return rowsOf(host, label).map(
    (row) => row.querySelector("summary > span:last-child")?.textContent,
  );
}

/** What `host` says of its fields refused, in order. */
function errorsIn(host: HTMLElement): string[] {
  return [...host.querySelectorAll(".provatia-field-error")].map(
    ({ textContent }) => textContent,
  );
}

/** The field of `host` called `label`, if it shows one. */
function fieldOf(
  host: HTMLElement,
  label: string,
): HTMLInputElement | undefined {
  return [...host.querySelectorAll("label")].find(
    ({ textContent }) => textContent === label,
  )?.control as HTMLInputElement | undefined;
}

/** Presses the choice `label` of `row`, which is opened for it. */
async function choose(
  row: HTMLDetailsElement | undefined,
  label: string,
): Promise<void> {
  if (row === undefined) {
    throw new Error(`no row holds ${label}`);
  }
  row.open = true;
  const field = [...row.querySelectorAll("label")].find(({ textContent }) =>
    textContent.startsWith(label),
  );
  await userEvent.click(field ?? row);
}

test("moving, removing, and changing an item of an assembly of 100 renders no entry that it leaves as it was", async () => {
  const asked: string[] = [];
  answerRequests((path) => {
    const [, ids = ""] = path.split("?ids=");
    asked.push(path);
    return {
      data: ids.split(",").map((id) => ({
        id,
        kind: "item",
        title: `Item ${id}`,
        qti_identifier: id,
        version: 2,
      })),
    };
  });
  const { assembly: words } = ITEM_BANK;
  // The name of an entry's list of versions is made as it is rendered.
  const naming = vi.spyOn(words, "versionOf");
  onTestFinished(() => naming.mockRestore());
  const rendered = () => naming.mock.calls.map(([name]) => name);
  const { host } = showScreen(
    <AssemblyEditor
      draftKey="test"
      initial={draftOf(100)}
      known={new Map()}
      submitLabel={words.assemble}
    />,
  );
  const names = () =>
    [...host.querySelectorAll("li li .staff-entry-name p")].map(
      (name) => name.textContent,
    );
  await expect.poll(() => names().at(-1)).toBe("Item itm_99");
  // One request reads them all.
  expect(asked).toHaveLength(1);
  naming.mockClear();

  buttonOf(host, ENGLISH.order.moveDown("Item itm_0")).click();
  await expect
    .poll(() => names().slice(0, 2))
    .toEqual(["Item itm_1", "Item itm_0"]);
  buttonOf(host, words.removeItem("Item itm_1")).click();
  await expect.poll(names).toHaveLength(99);
  expect(rendered()).toEqual([]);

  const version = [...host.querySelectorAll("select")].find((select) =>
    select.labels[0]?.textContent.includes("Item itm_5"),
  );
  if (version === undefined) {
    throw new Error("the item shows no list of versions");
  }
  version.value = "1";
  version.dispatchEvent(new Event("change", { bubbles: true }));
  await expect.poll(() => rendered().length).toBeGreaterThan(0);
  expect(new Set(rendered())).toEqual(new Set(["Item itm_5"]));
});

/** platform/staff-interface/tests#Setting that is not the default */
test("what the settings hold is read without opening them", async () => {
  const { assembly: words } = ITEM_BANK;
  const { host } = showEditor(
    draftOf(3, { select: "2", isShuffled: true }),
    [],
  );
  expect(saidBy(host, words.itemSettings)).toEqual([
    "2 of 3 questions, shuffled",
  ]);
  const said = () => saidBy(host, words.testSettings)[0];
  expect(said()).toBe(
    "Questions in order, score in points, candidates see the total",
  );
  expect(host.textContent).toContain(words.itemsHeld(3, 4.5));

  const [row] = rowsOf(host, words.testSettings);
  await choose(row, words.scoreScales.out_of_100.label);
  await userEvent.fill(host.querySelector("[name=pass_score]") ?? host, "60");
  await userEvent.click(row?.querySelector("summary") ?? host);
  expect(row?.open).toBe(false);
  expect(said()).toBe(
    "Questions in order, score out of 100, pass mark 60, candidates see the total",
  );
});

test("question sets that candidates move through together say and take the same answers", async () => {
  const { assembly: words } = ITEM_BANK;
  const set = (id: string, rules: DraftSection["rules"]) => ({
    ...sectionOfSet({ id, version: 1 }, id),
    rules,
  });
  const { host } = showEditor(
    newDraft(PROPOSED, [
      set("sec_1", {}),
      set("sec_2", { may_comment: true }),
      { ...set("sec_3", { may_comment: true }), closesBefore: true },
    ]),
    [],
  );
  const comment = "Comments allowed";
  const said = () =>
    saidBy(host, words.sectionSettings).map((row) => row?.includes(comment));
  await expect.poll(said).toEqual([false, false, true]);
  expect(
    saidBy(host, words.sectionSettings).map((row) =>
      row?.toLowerCase().includes(words.said.closesBefore),
    ),
  ).toEqual([false, false, true]);
  const [, second] = rowsOf(host, words.sectionSettings);
  await choose(second, words.answering.mayComment);
  await expect.poll(said).toEqual([true, true, true]);
});

/** platform/staff-interface/tests#Class test */
test("a test of a title, a time, and questions has one section and a score out of 100", async () => {
  const { assembly: words } = ITEM_BANK;
  const ids = Array.from({ length: 20 }, (_, index) => `itm_${String(index)}`);
  const { host, sent } = showEditor(newDraft(PROPOSED, [sectionOf(ids)]), []);
  // Nothing else is asked before a row is opened.
  const asked = [...host.querySelectorAll("input")].filter(
    (input) => input.closest("details:not([open])") === null,
  );
  expect(asked.map(({ name }) => name)).toEqual(["title", "time_limit"]);
  expect(host.querySelector("h3")).toBeNull();
  await userEvent.fill(fieldOf(host, words.title) ?? host, "Moons");
  await userEvent.fill(fieldOf(host, words.timeLimit) ?? host, "45");
  buttonOf(host, words.submitNew).click();
  await expect.poll(sent).toBeDefined();
  expect(sent()).toEqual({
    title: "Moons",
    navigation_mode: "nonlinear",
    explanations_shown: "after_test",
    time_limit_seconds: 2700,
    scores_shown: { total_label: "Total" },
    score_scale: "out_of_100",
    parts: [
      { sections: [{ title: "Moons", items: ids.map((item) => ({ item })) }] },
    ],
  });
});

test("a second section asks both for what a test of one has for itself, and its title takes the focus", async () => {
  const { assembly: words } = ITEM_BANK;
  const { host, sent } = showEditor(
    draftOf(1, { rules: { may_comment: true } }),
    [],
  );
  expect(fieldOf(host, words.sectionTitle)).toBeUndefined();
  expect(fieldOf(host, words.sectionTimeLimit)).toBeUndefined();
  expect(fieldOf(host, words.closesBefore)).toBeUndefined();

  buttonOf(host, words.addSection).click();
  await expect
    .poll(() => document.activeElement?.getAttribute("name"))
    .toBe("section-1");
  await userEvent.keyboard("Essay");
  expect(
    [...host.querySelectorAll("h3")].map(({ textContent }) => textContent),
  ).toContain(words.sectionNumber(2));
  // A section without questions has no settings yet.
  expect(rowsOf(host, words.sectionSettings)).toHaveLength(1);
  expect(fieldOf(host, words.sectionTimeLimit)).toBeDefined();
  buttonOf(host, words.submitNew).click();
  await expect.poll(sent).toBeDefined();
  // The new one begins with the answers of the one before it.
  expect(sent()).toMatchObject({
    parts: [
      {
        sections: [
          { title: "", rules: { may_comment: true } },
          { title: "Essay", rules: { may_comment: true } },
        ],
      },
    ],
  });

  // What was asked stays once the other is gone, and can be taken back.
  await expect.poll(() => host.querySelector("[role=alert]")).not.toBeNull();
  buttonOf(host, words.removeSectionNamed("Essay")).click();
  await expect.poll(() => host.querySelector("[name=section-1]")).toBeNull();
  expect(document.activeElement?.textContent).toBe(words.questions);
  expect(fieldOf(host, words.sectionTitle)).toBeDefined();
});

test("a removal is not taken back while the test is saved without what was removed", async () => {
  const { assembly: words } = ITEM_BANK;
  const saved = heldAnswer();
  answerRequests((path) =>
    path === "/v1/tests" ? saved.answer : { data: [] },
  );
  const { host } = showScreen(
    <Toasts>
      <AssemblyEditor
        draftKey={crypto.randomUUID()}
        initial={draftOf(2)}
        known={knownOf(draftOf(2))}
        submitLabel={words.submitNew}
      />
    </Toasts>,
  );
  press(buttonOf(host, words.removeItem("Item itm_0")));
  await shownButton(host, ENGLISH.undo);
  buttonOf(host, words.submitNew).click();
  await expect.poll(() => host.textContent).toContain(words.sending);
  expect(() => buttonOf(host, ENGLISH.undo)).toThrow();
});

test("the last question removed while others are sought gives the focus to the search", async () => {
  const { assembly: words } = ITEM_BANK;
  const { host } = showEditor(draftOf(1), []);
  await userEvent.click(buttonOf(host, words.addItemsTo(words.thisTest)));
  await userEvent.click(buttonOf(host, words.removeItem("Item itm_0")));
  await drawn();
  expect(document.activeElement).toBe(
    fieldOf(host, ENGLISH.content.titleContains),
  );
});

test("the labels of a pass mark and of what has no topic are asked for once they are needed, and the second is proposed", async () => {
  const { assembly: words } = ITEM_BANK;
  const known = ["Ratios", "Ratios", undefined].map((topic, index) => ({
    id: `itm_${String(index)}`,
    kind: "item" as const,
    title: `Item ${String(index)}`,
    qti_identifier: `item-${String(index)}`,
    version: 1,
    created_at: "2026-12-05T09:00:00Z",
    ...(topic === undefined ? {} : { topic }),
  }));
  let sent: unknown;
  answerRequests((path, body) => {
    if (path !== "/v1/tests") {
      return { data: [] };
    }
    sent = JSON.parse(body ?? "");
    return Response.json(
      {
        status: 422,
        code: "invalid_request",
        detail: "a field is not valid",
        errors: [
          { field: "/pass_score", detail: "is above the maximum" },
          {
            field: "/parts/0/sections/0/pass_score",
            detail: "is above the maximum",
          },
          { field: "/scores_shown", detail: "gives too many" },
        ],
      },
      {
        status: 422,
        headers: { "Content-Type": "application/problem+json" },
      },
    );
  });
  const { host } = showScreen(
    <AssemblyEditor
      draftKey="passing"
      initial={draftOf(3, { title: "Moons" })}
      known={new Map(known.map((item) => [item.id, item]))}
      submitLabel={words.submitNew}
    />,
  );
  const labelled = (label: string) => fieldOf(host, label);
  expect(host.textContent).toContain(
    "Ratios: 2 questions, without a topic: 1 question.",
  );
  expect(labelled(words.passLabel)).toBeUndefined();
  expect(labelled(words.withoutTopicLabel)).toBeUndefined();
  const row = rowsOf(host, words.itemSettings)[0]?.querySelector("summary");
  await userEvent.click(row ?? host);
  await userEvent.fill(labelled(words.sectionPassScore) ?? host, "2,5");
  expect(row?.textContent).toContain(words.said.passScore("2,5"));
  await expect.poll(() => labelled(words.passLabel)?.value).toBe("");
  await choose(rowsOf(host, words.testSettings)[0], words.scoresOf.topic);
  await userEvent.fill(labelled(words.passLabel) ?? host, "Reached");
  await expect
    .poll(() => labelled(words.withoutTopicLabel)?.value)
    .toBe("Other");
  await userEvent.fill(labelled(words.withoutTopicLabel) ?? host, "The rest");
  buttonOf(host, words.submitNew).click();
  await expect
    .poll(() => errorsIn(host))
    .toEqual([
      words.rules.sectionPassScore,
      words.rules.settings["/pass_score"],
      words.rules.settings["/scores_shown"],
    ]);
  expect(sent).toMatchObject({
    pass_label: "Reached",
    scores_shown: {
      total_label: "Total",
      each: "topic",
      without_topic_label: "The rest",
    },
    parts: [{ sections: [{ pass_score: 2.5 }] }],
  });
});

/** platform/staff-interface/tests#Rules not opened */
test("the rules nobody opened are sent as those of QTI", async () => {
  const { answering, itemSettings, submitNew } = ITEM_BANK.assembly;
  const { host, sent } = showEditor(
    newDraft(PROPOSED, [sectionOf(["itm_1"])]),
    [],
  );
  expect(saidBy(host, itemSettings)).toEqual(["Every question, in this order"]);
  // Only answers handed in one by one can be tried again or be asked for.
  expect(fieldOf(host, answering.mayComment)).toBeDefined();
  expect(host.textContent).not.toContain(answering.triesAtEach);
  expect(host.textContent).not.toContain(answering.needsAnswers);
  buttonOf(host, submitNew).click();
  await expect.poll(sent).toBeDefined();
  expect(sent()).toHaveProperty("explanations_shown", "after_test");
  expect(sent()).not.toHaveProperty("parts.0.rules");
  expect(sent()).not.toHaveProperty("parts.0.sections.0.rules");
});

/** platform/staff-interface/tests#Explanations after the test chosen again */
test("tries and complete answers are asked for, said, and sent only with explanations after each question", async () => {
  const { answering, explanationsWhen, itemSettings, submitNew, testSettings } =
    ITEM_BANK.assembly;
  const { host, sent } = showEditor(
    newDraft(PROPOSED, [sectionOf(["itm_1"])]),
    [],
  );
  const [ofTest] = rowsOf(host, testSettings);
  const [ofItems] = rowsOf(host, itemSettings);
  await choose(ofTest, explanationsWhen.after_each_item.label);
  await expect
    .poll(() => ofItems?.textContent)
    .toContain(answering.triesAtEach);
  expect(saidBy(host, testSettings)[0]).toContain(
    "explanation after each question",
  );
  await choose(ofItems, answering.needsAnswers);
  await userEvent.selectOptions(
    ofItems?.querySelector("select") ?? host,
    answering.tries(2),
  );
  await expect
    .poll(() => saidBy(host, itemSettings))
    .toEqual([
      "Every question, in this order, 2 tries, complete answers needed",
    ]);
  buttonOf(host, submitNew).click();
  await expect.poll(sent).toMatchObject({
    explanations_shown: "after_each_item",
    parts: [
      {
        sections: [
          { rules: { tries: 2, may_skip: false, may_be_incomplete: false } },
        ],
      },
    ],
  });

  await choose(ofTest, explanationsWhen.after_test.label);
  await expect
    .poll(() => ofItems?.textContent)
    .not.toContain(answering.triesAtEach);
  expect(saidBy(host, itemSettings)).toEqual(["Every question, in this order"]);
  buttonOf(host, submitNew).click();
  await expect.poll(sent).toHaveProperty("explanations_shown", "after_test");
  expect(sent()).not.toHaveProperty("parts.0.sections.0.rules");
});

/** platform/staff-interface/tests#Rule stated through the API */
test("a rule that the form does not ask is said and kept", async () => {
  const { answering, itemSettings, submitNew } = ITEM_BANK.assembly;
  const rules = { may_read_again: false };
  const { host, sent } = showEditor(draftOf(1, { rules }), []);
  expect(saidBy(host, itemSettings)[0]).toContain("other rules for answering");
  expect(host.textContent).toContain(answering.others);
  await choose(rowsOf(host, itemSettings)[0], answering.mayComment);
  buttonOf(host, submitNew).click();
  await expect.poll(sent).toBeDefined();
  expect(sent()).toHaveProperty("parts.0.sections.0.rules", {
    ...rules,
    may_comment: true,
  });
});

/** platform/staff-interface/questions#Instructions with a formula that cannot be read */
test("a test is not sent while the instructions of its section hold a formula that cannot be read, which its row opens on", async () => {
  const { assembly: words } = ITEM_BANK;
  const draft = draftOf(1);
  const { host, sent } = showEditor(
    {
      ...draft,
      sections: draft.sections.map((section) => ({
        ...section,
        instructions: `<p>${mathmlOf(String.raw`\unknown`)}</p>`,
      })),
    },
    [],
  );
  buttonOf(host, words.submitNew).click();
  await expect
    .poll(() => document.activeElement?.textContent)
    .toContain(words.rules.instructions);
  expect(document.activeElement?.closest("details")?.open).toBe(true);
  await expect
    .poll(() => host.textContent)
    .toContain(TEXT_EDITOR.unreadFormula);
  expect(sent()).toBeUndefined();
});

/** platform/staff-interface/tests#Refusal behind a closed row */
test("each refused time and text of instructions opens its row, and the first takes the focus", async () => {
  const { assembly: words } = ITEM_BANK;
  const { host } = showEditor(
    {
      ...draftOf(1, {
        timeLimit: "30",
        instructions: "<p>Read each <b>question</b> twice.</p>",
      }),
      leastTime: "60",
    },
    [
      { field: "/least_time_seconds", detail: "no" },
      { field: "/instructions", detail: "no" },
      { field: "/parts/0/sections/0/instructions", detail: "no" },
    ],
  );
  expect(saidBy(host, words.itemSettings)).toEqual([
    "Every question, in this order, 30 minutes, with instructions",
  ]);
  expect(saidBy(host, words.testSettings)[0]).toContain(
    "not finished before 60 minutes",
  );
  const rows = [
    ...rowsOf(host, words.itemSettings),
    ...rowsOf(host, words.testSettings),
  ];
  expect(rows.map(({ open }) => open)).toEqual([false, false]);

  buttonOf(host, words.submitNew).click();
  await expect
    .poll(() => errorsIn(host))
    .toEqual([words.rules.settings["/least_time_seconds"]]);
  expect(
    rows.map((row) => [
      row.open,
      row.textContent.includes(words.rules.instructions),
    ]),
  ).toEqual([
    [true, true],
    [true, true],
  ]);
  expect(rows[0]?.contains(document.activeElement)).toBe(true);
  // Instructions take no picture, so none is offered.
  await expect
    .poll(() => host.querySelectorAll("[contenteditable=true]").length)
    .toBe(2);
});

test("a refusal of what the form does not ask is said beside the button that saves", async () => {
  const { host } = showEditor(draftOf(1), [
    { field: "/parts/0/sections/0/qti_identifier", detail: "is taken" },
  ]);
  buttonOf(host, ITEM_BANK.assembly.submitNew).click();
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toContain("is taken");
});

/** platform/staff-interface/tests#Only whether they passed */
test("that they passed alone can be what candidates see of a test with a pass mark, and is the total once it has none", async () => {
  const { assembly: words } = ITEM_BANK;
  const { host, sent } = showEditor(draftOf(1), []);
  const submit = () => buttonOf(host, words.submitNew).click();
  const choice = (name: string) =>
    page.getByRole("radio", { name, exact: true });
  const passed = choice(words.scoresOf.passed);
  const passScore = page.getByRole("textbox", { name: words.passScore });
  const [row] = rowsOf(host, words.testSettings);
  await userEvent.click(row?.querySelector("summary") ?? host);
  expect(passed.query()).toBeNull();

  await passScore.fill("1");
  await expect.element(choice(words.scoresOf.total)).toBeChecked();
  await passed.click();
  expect(saidBy(host, words.testSettings)[0]).toContain(
    words.said.scoresOf.passed,
  );
  submit();
  await expect.poll(sent).toHaveProperty("pass_score", 1);
  expect(sent()).not.toHaveProperty("scores_shown");

  await passScore.fill("");
  await expect.element(choice(words.scoresOf.total)).toBeChecked();
  expect(passed.query()).toBeNull();
  // The row says it too, as the pass mark taken away may be of a section.
  expect(saidBy(host, words.testSettings)[0]).toContain(
    words.said.scoresOf.total,
  );
  submit();
  await expect
    .poll(sent)
    .toHaveProperty("scores_shown", { total_label: "Total" });
});

/** platform/staff-interface/tests#Essays of unequal points */
test("an author is told that a draw of unequal questions gives unequal papers, until the score is out of 100", async () => {
  const { unequalPapers: words } = ENGLISH;
  // A draw of questions of equal points gives papers of equal worth.
  const choices = draftOf(6, { title: "Choices", select: "5" });
  const essays = draftOf(10, { title: " ", select: "2" });
  const { host, sent } = showEditor(
    {
      ...choices,
      sections: [
        ...choices.sections,
        ...essays.sections.map((section) => ({
          ...section,
          key: "essays",
          items: section.items.slice(6),
        })),
      ],
    },
    [],
    1,
    [3, 3, 3, 3, 3, 3, 5, 1, 3, 2],
  );
  await expect.poll(() => host.textContent).toContain(words.worth(18, 23));
  expect(host.textContent).toContain(
    `${words.worth(18, 23)}Section 2 gives each candidate 2 of 4 questions, and their points differ. ${words.evened}`,
  );

  await userEvent.click(page.getByRole("button", { name: words.even }));

  expect(host.textContent).not.toContain(words.worth(18, 23));
  await userEvent.click(
    page.getByRole("button", { name: ITEM_BANK.assembly.submitNew }),
  );
  await expect.poll(sent).toMatchObject({ score_scale: "out_of_100" });
});

/** platform/staff-interface/tests#Easy and hard questions in one draw */
test("a draw of a test with a pass mark is said to decide who passes, and its setting how to keep it from that", async () => {
  const essays = draftOf(2, { title: "Essays", select: "1" });
  const { worth, drawnApart } = ENGLISH.unequalPapers;
  const { selectDescription } = ITEM_BANK.assembly;
  for (const [passScore, isSaid] of [
    ["3", true],
    ["", false],
  ] as const) {
    const { host } = showEditor({ ...essays, passScore }, [], 1, [5, 1]);
    await expect.poll(() => host.textContent).toContain(worth(1, 5));
    expect(host.textContent.includes(drawnApart)).toBe(isSaid);
    expect(host.textContent).toContain(selectDescription);
  }
});

/** platform/staff-interface/tests#Earlier version of a question among others */
test("nothing is said of the worth of papers while a question is taken in a version whose points are not known", async () => {
  const drawn = draftOf(2, { title: "Essays", select: "1" });
  const taking = (version: number) => ({
    ...drawn,
    sections: drawn.sections.map((section) => ({
      ...section,
      items: section.items.map((item, place) =>
        place === 0 ? { ...item, version } : item,
      ),
    })),
  });
  const { worth } = ENGLISH.unequalPapers;
  const latest = showEditor(taking(2), [], 2, [5, 1]);
  await expect.poll(() => latest.host.textContent).toContain(worth(1, 5));
  const earlier = showEditor(taking(1), [], 2, [5, 1]);
  await shownButton(earlier.host, ITEM_BANK.assembly.submitNew);
  expect(earlier.host.textContent).not.toContain(worth(1, 5));
});

test("the pass mark is of 100 or of the points as the author chooses", async () => {
  const { assembly: words } = ITEM_BANK;
  const { scoreScales } = words;
  const { host, sent } = showEditor(
    { ...draftOf(1), scale: "out_of_100", passScore: "75" },
    [{ field: "/pass_score", detail: "is above the maximum" }],
  );
  const passScore = () =>
    host.querySelector<HTMLInputElement>("[name=pass_score]");
  const label = () => passScore()?.labels?.[0]?.textContent;
  const refusal = () =>
    host.querySelector(".provatia-field-error")?.textContent;
  const points = page.getByRole("radio", { name: scoreScales.points.label });

  const [row] = rowsOf(host, words.testSettings);
  await userEvent.click(row?.querySelector("summary") ?? host);
  expect(label()).toBe(words.passScoreOutOf100);
  buttonOf(host, words.submitNew).click();
  await expect.poll(refusal).toBe(words.rules.passScoreOutOf100);
  expect(sent()).toMatchObject({ score_scale: "out_of_100", pass_score: 75 });

  await userEvent.click(points);
  await expect.poll(label).toBe(words.passScore);
  expect(passScore()?.value).toBe("75");
  buttonOf(host, words.submitNew).click();
  await expect.poll(refusal).toBe(words.rules.settings["/pass_score"]);
  expect(sent()).toMatchObject({ score_scale: "points", pass_score: 75 });
});

test("what keeps a score from being out of 100 is said at the question and at the choice, and a question that is gone at itself", async () => {
  const { assembly: words } = ITEM_BANK;
  const { host } = showEditor({ ...draftOf(2), scale: "out_of_100" }, [
    { field: "/score_scale", detail: "gives no points" },
    { field: "/parts/0/sections/0/items/1", detail: "has no maximum" },
  ]);
  const errors = () => errorsIn(host);
  buttonOf(host, words.submitNew).click();
  await expect
    .poll(errors)
    .toEqual([
      words.rules.itemWithoutMaximum,
      words.rules.settings["/score_scale"],
    ]);

  await userEvent.click(
    page.getByRole("radio", { name: words.scoreScales.points.label }),
  );
  buttonOf(host, words.submitNew).click();
  await expect
    .poll(errors)
    .toEqual([words.rules.item, words.rules.settings["/score_scale"]]);
});

test("a test whose saving was not answered is changed once it is known to be stored", async () => {
  const sent: string[] = [];
  answerRequests((path, body) => {
    if (body === undefined) {
      return { data: [] };
    }
    sent.push(path);
    return sent.length === 1
      ? Promise.reject(new TypeError("Failed to fetch"))
      : { id: "tst_1", version: sent.length - 1 };
  });
  const { submitNew, title } = ITEM_BANK.assembly;
  const { host } = showScreen(
    <Toasts>
      <AssemblyEditor
        draftKey={crypto.randomUUID()}
        initial={draftOf(1)}
        known={knownOf(draftOf(1))}
        submitLabel={submitNew}
      />
    </Toasts>,
  );
  buttonOf(host, submitNew).click();
  await expect.poll(() => host.querySelector("[role=alert]")).not.toBeNull();
  const field = [...host.querySelectorAll("label")].find(
    ({ textContent }) => textContent === title,
  )?.control;
  await userEvent.fill(field as HTMLInputElement, "Mars and its moons");
  buttonOf(host, submitNew).click();
  await expect.poll(() => window.location.pathname).toBe("/item-bank/tst_1");
  expect(host.textContent).toContain(ITEM_BANK.assembly.saved);
  expect(sent).toEqual(["/v1/tests", "/v1/tests", "/v1/tests/tst_1/versions"]);
});

test("what finds no room beside the name of a question stands under it at the end of the line", async () => {
  // Wider than a phone, and with text too large for one line.
  await page.viewport(660, 1440);
  document.documentElement.style.fontSize = "150%";
  onTestFinished(() => {
    document.documentElement.style.fontSize = "";
  });
  const { host } = showEditor(
    changed(draftOf(1), { kind: "add section" }),
    [],
    3,
  );
  const remove = buttonOf(host, ITEM_BANK.assembly.removeItem("Item itm_0"));
  const entry = remove.parentElement;
  const name = entry?.firstElementChild?.getBoundingClientRect();
  const { top, right } = remove.getBoundingClientRect();
  expect(top).toBeGreaterThanOrEqual(name?.bottom ?? Infinity);
  expect(right).toBeGreaterThanOrEqual(
    entry?.getBoundingClientRect().right ?? Infinity,
  );
});

test("the first control of a question takes no press beside it on its name", async () => {
  await page.viewport(1280, 720);
  const { host } = showEditor(draftOf(2), []);
  const [name, control] = host.querySelector(".staff-entry")?.children ?? [];
  expect(control?.localName).toBe("button");
  expect(control?.getBoundingClientRect().left).toBeGreaterThanOrEqual(
    name?.getBoundingClientRect().right ?? Infinity,
  );
});

/** platform/staff-interface/actions#Removal by a key pressed twice */
test("Enter pressed twice on the control that removes a question removes that one, and not the next", async () => {
  const { host } = showEditor(draftOf(3), []);
  const removing = (index: number) =>
    buttonOf(host, ITEM_BANK.assembly.removeItem(`Item itm_${String(index)}`));
  const start = performance.now();
  removing(0).focus();
  pressEnterAt(start);
  await expect.poll(() => document.activeElement).toBe(removing(1));
  pressEnterAt(start);
  await drawn();
  expect(document.activeElement).toBe(removing(1));
});

/** platform/staff-interface/loading#Slow or lost connection */
test("a test returned to whose questions are not read says why, and names them once they are asked for again", async () => {
  const { assembly: words } = ITEM_BANK;
  const [mars] = knownOf(draftOf(1)).values();
  let isBusy = false;
  answerRequests((path) =>
    path.startsWith("/v1/content?ids=")
      ? isBusy
        ? refused(503, "temporarily_unavailable")
        : { data: [mars] }
      : { data: path.includes("kind=item") ? [mars] : [] },
  );
  const screen = (
    <>
      <NewAssembly />
      <ReadsOfScreen />
    </>
  );
  const shown = showScreen(screen);
  const { host } = shown;
  (await shownButton(host, words.addItem("Item itm_0"))).click();
  await expect.poll(() => host.textContent).toContain(words.itemsHeld(1, 1.5));
  await drawn();
  shown.show(null);

  isBusy = true;
  shown.show(screen);
  await expect
    .poll(() => host.textContent)
    .toContain(ENGLISH.problems.temporarily_unavailable);
  isBusy = false;
  press(buttonOf(host, ENGLISH.retry));
  await expect.poll(() => host.textContent).toContain(words.itemsHeld(1, 1.5));
});

/** platform/staff-interface/tests#Question of an unfinished test deleted */
test("a question deleted since it was added is called that, and can be removed", async () => {
  const { assembly: words } = ITEM_BANK;
  answerRequests(() => ({ data: [] }));
  const { host } = showScreen(
    <AssemblyEditor
      draftKey={crypto.randomUUID()}
      initial={draftOf(2)}
      known={knownOf(draftOf(1))}
      submitLabel={words.submitNew}
    />,
  );
  const names = () =>
    [...host.querySelectorAll(".staff-entry-name p")].map(
      ({ textContent }) => textContent,
    );
  await expect.poll(names).toEqual(["Item itm_0", words.deletedItem]);
  press(buttonOf(host, words.removeItem(words.deletedItem)));
  await expect.poll(names).toEqual(["Item itm_0"]);
});

test("the points of a section are said where those of the version of each question are known", () => {
  const { assembly: words } = ITEM_BANK;
  const [item] = draftOf(1).sections[0]?.items ?? [];
  const taking = (version: number) =>
    showEditor(
      draftOf(1, { items: item === undefined ? [] : [{ ...item, version }] }),
      [],
      2,
    ).host.textContent;
  expect(taking(2)).toContain(words.itemsHeld(1, 1.5));
  expect(taking(1)).not.toContain(words.itemsHeld(1, 1.5));
});
