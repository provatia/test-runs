/** Filling a test template with an author's questions, and creating its test. */
import type { ListedContent, TestTemplate } from "@provatia/platform-client";
import "@provatia/tokens/tokens.css";
import { expect, onTestFinished, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import "../../../../../src/components/components.css";
import { ENGLISH } from "../../../../../src/locales/english.ts";
import { ENGLISH as ITEM_BANK } from "../../../../../src/locales/item-bank/english.ts";
import { ENGLISH as WORDS } from "../../../../../src/locales/new-test/english.ts";
import { questionStrings } from "../../../../../src/locales/part-strings.ts";
import { ENGLISH as QUESTION } from "../../../../../src/locales/question/english.ts";
import { SectionScreen } from "../../../../../src/screens/item-bank/new-test/section.tsx";
import { Template } from "../../../../../src/screens/item-bank/new-test/template.tsx";
import { PasteQuestions } from "../../../../../src/screens/item-bank/question/paste/paste-questions.tsx";
import "../../../../../src/staff.css";
import { Toasts } from "../../../../../src/toast.tsx";
import {
  answerRequests,
  arrived,
  buttonOf,
  enlargeText,
  keptDrafts,
  otherTab,
  press,
  refused,
  type Shown,
  shownButton,
  showScreen,
} from "../../../../support.tsx";
import {
  CIVIL_SERVICE,
  ENGLISH_FOR_GUIDES,
} from "../../../../test-templates.ts";

await questionStrings.load("en");

const { template: words, section: sectionWords } = WORDS;
const { answers, assembly } = ITEM_BANK;

/** A template whose sections are called as those of the other. */
const ANOTHER: TestTemplate = { ...CIVIL_SERVICE, id: "another-template" };

/** A template that has a page of instructions between two test parts. */
const WITH_PAGE: TestTemplate = {
  ...CIVIL_SERVICE,
  id: "with-instructions",
  parts: ["First", "Before the second", "Second"].map((title, index) => ({
    title,
    ...(index !== 1 && { time_limit_seconds: 1800 }),
    sections: [
      {
        qti_identifier: `S${String(index + 1)}`,
        title,
        question_count: index === 1 ? 0 : 1,
        question_kinds: index === 1 ? [] : ["choice"],
        points: index === 1 ? 0 : 5,
        answer_points: { least: 0, most: index === 1 ? 0 : 5 },
      },
    ],
  })),
};

/** The question or the set `number` of the item bank. */
function listed(
  number: number | string,
  given: Partial<ListedContent> = {},
): ListedContent {
  return {
    id: `itm_${String(number)}`,
    kind: "item",
    title: `Question ${String(number)}`,
    qti_identifier: `q-${String(number)}`,
    question_kinds: ["choice"],
    points: 5,
    answer_points: [{ least: 0, most: 5 }],
    version: 1,
    created_at: "2026-12-05T09:00:00Z",
    ...given,
  };
}

/** A question or a set of the item bank that states no points. */
function unscored(
  kind: ListedContent["kind"],
  id: string,
  title: string,
): ListedContent {
  return {
    id,
    kind,
    title,
    qti_identifier: id,
    version: 1,
    created_at: "2026-12-05T09:00:00Z",
  };
}

/**
 * `count` questions of 5 points, from the number `first`, whose worst answer
 * gives `least`.
 */
function questions(
  first: number,
  count: number,
  least = 0,
): readonly ListedContent[] {
  return Array.from({ length: count }, (_, index) =>
    listed(first + index, { answer_points: [{ least, most: 5 }] }),
  );
}

/** What the platform holds, which a test changes as a colleague would. */
interface Bank {
  content: readonly ListedContent[];
  templates?: readonly TestTemplate[];
  /** How many questions each set has, and how many it gives. */
  sets?: Readonly<Record<string, { items: number; select?: number }>>;
  /** Answers the creation of a test. */
  create?: (body: string, key?: string | null) => unknown;
}

/** Answers for `bank` until the test finishes; returns the paths asked for. */
function hold(bank: Bank): () => readonly string[] {
  return answerRequests((path, body, headers) => {
    const { pathname, searchParams } = new URL(path, window.location.href);
    if (body !== undefined) {
      return bank.create?.(body, headers.get("idempotency-key"));
    }
    if (pathname.startsWith("/v1/test-templates/")) {
      const { templates = [CIVIL_SERVICE, ANOTHER, ENGLISH_FOR_GUIDES] } = bank;
      return templates.find(({ id }) => pathname.endsWith(id));
    }
    if (pathname.startsWith("/v1/question-sets/")) {
      const id = pathname.slice("/v1/question-sets/".length);
      const { items = 0, select } = bank.sets?.[id] ?? {};
      const set = bank.content.find((each) => each.id === id);
      return {
        id,
        version: 1,
        points: set?.points,
        question_set: {
          title: set?.title,
          items: Array.from({ length: items }, () => ({ item: "itm_1" })),
          select,
        },
      };
    }
    const ids = searchParams.get("ids")?.split(",");
    const kind = searchParams.get("kind");
    return {
      data: bank.content.filter((each) =>
        ids === undefined ? each.kind === kind : ids.includes(each.id),
      ),
    };
  });
}

/** The section `section` of `template`, as its screen is opened. */
function sectionOf(template: TestTemplate, section: string) {
  return (
    <SectionScreen
      key={`${template.id} ${section}`}
      template={template.id}
      section={section}
    />
  );
}

/** Text of what `host` shows as `selector`, or nothing. */
function textOf(host: HTMLElement, selector: string): string | undefined {
  return host.querySelector(selector)?.textContent;
}

/** The row of `host` whose title is `title`. */
function rowOf(host: HTMLElement, title: string): HTMLElement | undefined {
  return [...host.querySelectorAll<HTMLElement>(".provatia-row")].find(
    (row) => row.querySelector(".provatia-row-title")?.textContent === title,
  );
}

/** Presses the button `name`, after which `count` are chosen. */
async function choose(
  host: HTMLElement,
  name: string,
  count: number,
): Promise<void> {
  press(await shownButton(host, name));
  await expect
    .poll(() => host.querySelectorAll(".provatia-ordered-list-content").length)
    .toBe(count);
}

/** Opens `section` and adds all that its search shows. */
async function fillWith(
  { host, show }: Shown,
  bank: Bank,
  section: string,
  content: readonly ListedContent[],
): Promise<void> {
  bank.content = content;
  show(sectionOf(CIVIL_SERVICE, section));
  await choose(host, assembly.addShown(content.length), content.length);
}

/** What the author has of TWK, TIU, and TKP once 1 question is missing. */
async function oneMissing(shown: Shown, bank: Bank): Promise<void> {
  const twk = questions(1, 29);
  const tiu = questions(101, 35);
  const tkp = questions(201, 45, 1);
  await fillWith(shown, bank, "TWK", twk);
  await fillWith(shown, bank, "TIU", tiu);
  await fillWith(shown, bank, "TKP", tkp);
  bank.content = [...twk, ...tiu, ...tkp];
}

/** platform/staff-interface/tests#Seven sections to fill */
test("of many things that are missing the first three are named, and the others counted", async () => {
  const template = {
    ...CIVIL_SERVICE,
    parts: CIVIL_SERVICE.parts.map((part) => ({
      ...part,
      sections: part.sections.slice(0, 1).flatMap((section) =>
        Array.from("ABCDEFG", (title) => ({
          ...section,
          qti_identifier: title,
          title,
        })),
      ),
    })),
  };
  hold({ content: [], templates: [template] });

  const { host } = showScreen(<Template id={template.id} />);

  await expect
    .poll(() => textOf(host, "[role=status]"))
    .toBe(
      `${words.missing}: ${words.theTitle} \u00b7 A \u00b7 B \u00b7 ${words.more(5)}`,
    );
});

/** platform/staff-interface/tests#Points still missing */
test("a section names the points it lacks, and the creation leads to it", async () => {
  const bank: Bank = { content: [] };
  const requests = hold(bank);
  const shown = showScreen(null);
  const { host, show } = shown;
  await oneMissing(shown, bank);

  show(<Template id={CIVIL_SERVICE.id} />);

  const twk = () => rowOf(host, "Tes Wawasan Kebangsaan");
  await expect
    .poll(() => twk()?.querySelector(".provatia-row-value")?.textContent)
    .toBe(words.points(145, 150));
  expect(twk()?.querySelector("mark")?.textContent).toBe(words.lacks.points(5));
  expect(textOf(host, "[role=status]")).toBe(
    `${words.missing}: ${words.theTitle} \u00b7 Tes Wawasan Kebangsaan`,
  );
  await userEvent.fill(host.querySelector("input") ?? host, "April practice");
  press(buttonOf(host, words.create));
  await expect
    .poll(() => document.activeElement?.closest(".provatia-row"))
    .toBe(twk());
  expect(document.activeElement?.textContent).toContain(
    `${words.lacks.points(5)} \u00b7 ${words.asks(150)}`,
  );
  // The 109 questions chosen are read again in two lists, and none by itself.
  const reread = requests().filter((path) => path.includes("ids="));
  expect(reread.slice(-2).map((path) => path.split(",").length)).toEqual([
    100, 9,
  ]);
  expect(requests().filter((path) => path.includes("/itm_"))).toEqual([]);
});

/** platform/staff-interface/tests#Essay among questions of one answer */
test("a question of another kind says so beside it, and counts", async () => {
  const essay = listed("essay", { question_kinds: ["essay"] });
  hold({ content: [essay, listed(1)] });
  const { host } = showScreen(sectionOf(CIVIL_SERVICE, "TWK"));
  await choose(host, assembly.addItem(essay.title), 1);
  await expect
    .poll(() => textOf(host, ".staff-sum [role=status]"))
    .toContain(words.points(5, 150));
  const note = sectionWords.otherKind(ENGLISH.content.questionKinds.choice);
  expect(textOf(host, ".provatia-ordered-list-content")).toContain(note);
  expect(rowOf(host, essay.title)?.textContent).toContain(note);
  expect(rowOf(host, "Question 1")?.textContent).not.toContain(note);
});

/** platform/staff-interface/accessibility#Long refusal of a list */
test.each([
  ["100%", 640, ".staff-sum"],
  ["200%", 640, ".staff-sum"],
  ["100%", 256, ".staff-refusal-of-rows"],
])(
  "with the text at %s in a window %i pixels high, neither the sum nor what a set is refused for hides a control that has the focus",
  async (size, height, atTop) => {
    await page.viewport(320, height);
    enlargeText(size);
    hold({
      content: Array.from({ length: 20 }, (_, index) =>
        unscored("section", `sec_${String(index)}`, `Set ${String(index)}`),
      ),
      sets: { sec_19: { items: 20, select: 5 } },
    });
    const { host, show } = showScreen(
      <div className="staff-main">{sectionOf(CIVIL_SERVICE, "TWK")}</div>,
    );
    press(await shownButton(host, sectionWords.sets));
    press(await shownButton(host, assembly.addItem("Set 19")));
    await expect
      .poll(() => textOf(host, "[role=alert]"))
      .toBe(sectionWords.someOfSet("Set 19", 5, 20));
    await arrived();
    const placeOf = (selector: string) =>
      host.querySelector(selector)?.getBoundingClientRect() ?? new DOMRect(NaN);
    const buttons = [
      ...host.querySelectorAll<HTMLElement>(".provatia-row button"),
    ].reverse();
    expect(buttons).toHaveLength(20);
    buttons[0]?.focus();
    const refused = placeOf(".staff-refusal-of-rows");
    expect(refused.bottom - placeOf(".staff-sum").bottom).toBeGreaterThan(
      Math.min(refused.height, 0.33 * height) - 2,
    );
    expect(document.elementFromPoint(160, 10)?.closest(atTop)).not.toBeNull();
    for (const button of buttons.slice(1)) {
      await userEvent.tab({ shift: true });
      expect(document.activeElement).toBe(button);
      const { top } = button.getBoundingClientRect();
      expect(top).toBeGreaterThanOrEqual(
        placeOf(".staff-refusal-of-rows").bottom,
      );
      expect(top).toBeGreaterThanOrEqual(placeOf(".staff-sum").bottom);
    }

    // What is gone takes no room from the next screen.
    show(null);
    expect(document.documentElement.style.getPropertyValue("--staff-sum")).toBe(
      "",
    );
  },
);

/** platform/staff-interface/tests#Set for a section */
test("a set of a section's points completes it, and one whose points are not certain says why not", async () => {
  hold({
    content: [
      {
        ...unscored("section", "sec_whole", "Insight"),
        points: 150,
        answer_points: [{ least: 0, most: 5 }],
      },
      unscored("section", "sec_some", "At random"),
    ],
    sets: {
      sec_whole: { items: 30 },
      sec_some: { items: 20, select: 5 },
    },
  });
  const { host } = showScreen(sectionOf(CIVIL_SERVICE, "TWK"));
  press(await shownButton(host, sectionWords.sets));
  press(await shownButton(host, assembly.addItem("At random")));
  await expect
    .poll(() => textOf(host, "[role=alert]"))
    .toBe(sectionWords.someOfSet("At random", 5, 20));
  const add = buttonOf(host, assembly.addItem("Insight"));
  add.focus();
  press(add);
  await expect
    .poll(() => textOf(host, ".staff-sum [role=status]"))
    .toBe(`${words.points(150, 150)} ${sectionWords.whole}`);
  expect(
    textOf(host, ".provatia-ordered-list-content .provatia-row-note"),
  ).toBe(`${words.count(30)} \u00b7 ${sectionWords.points(150)}`);
  // The button that had the focus is gone with what it added.
  expect(document.activeElement).toBe(
    host.querySelector(".staff-sum [role=status]"),
  );
});

/** platform/staff-interface/tests#Question for a place */
test("each place shows what it asks for, and a question of other points why it cannot take one", async () => {
  hold({
    content: [
      listed("five"),
      listed("nine", { points: 9 }),
      unscored("item", "itm_none", "Question none"),
    ],
  });
  const { host } = showScreen(sectionOf(ENGLISH_FOR_GUIDES, "WRITING"));
  const nine = await shownButton(host, assembly.addItem("Question nine"));
  expect(rowOf(host, sectionWords.place(2, 2))?.textContent).toContain(
    sectionWords.asksFor(9),
  );
  expect(rowOf(host, "Question five")?.textContent).toContain(
    sectionWords.otherPoints(9),
  );
  expect(rowOf(host, "Question none")?.textContent).toContain(
    sectionWords.noPoints,
  );
  expect(rowOf(host, "Question five")?.textContent).not.toContain(assembly.add);
  press(nine);
  await expect
    .poll(() =>
      textOf(host, ".provatia-ordered-list-content .provatia-row-note"),
    )
    .toContain(sectionWords.place(1, 1));
  expect(rowOf(host, sectionWords.place(1, 1))).toBeUndefined();
  expect(textOf(host, ".staff-sum mark")).toBe(words.lacks.questions(1));
});

/** platform/staff-interface/tests#Wrong answer without its cost */
test("a question whose answers give other than the section asks for says what they must, and one that shows nothing that it is not known", async () => {
  hold({
    content: [
      listed("free", { points: 1, answer_points: [{ least: 0, most: 1 }] }),
      listed("costs", {
        points: 1,
        answer_points: [{ least: -0.25, most: 1 }],
      }),
      unscored("item", "itm_dark", "Question dark"),
    ].map((question) => ({ points: 1, ...question })),
  });
  const { host } = showScreen(sectionOf(ENGLISH_FOR_GUIDES, "READING"));
  await shownButton(host, assembly.addItem("Question costs"));
  expect(rowOf(host, "Question free")?.textContent).toContain(
    answers.mustGive(-0.25, 1),
  );
  expect(rowOf(host, "Question free")?.textContent).not.toContain(assembly.add);
  press(buttonOf(host, assembly.addItem("Question dark")));
  await expect
    .poll(() =>
      textOf(host, ".provatia-ordered-list-content .provatia-row-note"),
    )
    .toContain(answers.areUnknown);
});

/** platform/staff-interface/tests#Question changed since to one right option */
test("a question that scores another way since it was chosen is named with what it must give, and no test is created", async () => {
  const [part] = CIVIL_SERVICE.parts;
  const template: TestTemplate = {
    ...CIVIL_SERVICE,
    parts: [
      {
        title: "Attitude",
        sections: (part?.sections ?? [])
          .slice(-1)
          .map((section) => ({ ...section, question_count: 1, points: 5 })),
      },
    ],
  };
  const bank: Bank = { content: questions(1, 1, 1), templates: [template] };
  const requests = hold(bank);
  const { host, show } = showScreen(sectionOf(template, "TKP"));
  await choose(host, assembly.addItem("Question 1"), 1);
  show(<Template id={template.id} />);
  await expect.poll(() => host.querySelector("input")).not.toBeNull();
  await userEvent.fill(host.querySelector("input") ?? host, "April practice");
  const said = () => textOf(host, "[role=status]");
  await expect.poll(said).toBe(words.whole);

  bank.content = [listed(1, { version: 2 })];
  show(null);
  show(<Template id={template.id} />);
  await expect
    .poll(said)
    .toBe(`${words.otherScoring}: Tes Karakteristik Pribadi`);
  press(buttonOf(host, words.create));
  await expect
    .poll(() => document.activeElement?.textContent)
    .toContain(answers.mustGive(1, 5));
  expect(requests().filter((path) => path.endsWith("/tests"))).toEqual([]);
});

/** platform/staff-interface/tests#Question deleted since it was chosen */
test("a question deleted since it was chosen is named, and no longer counts", async () => {
  const bank: Bank = { content: questions(1, 2) };
  hold(bank);
  const { host, show } = showScreen(sectionOf(CIVIL_SERVICE, "TWK"));
  await choose(host, assembly.addShown(2), 2);
  bank.content = questions(2, 1);
  show(<Template id={CIVIL_SERVICE.id} />);
  const value = () =>
    rowOf(host, "Tes Wawasan Kebangsaan")?.querySelector(".provatia-row-value")
      ?.textContent;
  await expect.poll(value).toBe(words.points(5, 150));
  show(sectionOf(CIVIL_SERVICE, "TWK"));
  await expect
    .poll(() =>
      [...host.querySelectorAll(".provatia-ordered-list-content")]
        .filter((entry) => entry.querySelector("mark") !== null)
        .map((entry) => entry.querySelector("p")?.textContent),
    )
    .toEqual(["Question 1"]);
  expect(textOf(host, ".provatia-ordered-list-content mark")).toBe(
    words.isGone,
  );
});

/** platform/staff-interface/tests#Two templates over several days */
test("what is chosen outlives the browser, and stays with its template", async () => {
  hold({ content: questions(1, 2) });
  const first = showScreen(sectionOf(CIVIL_SERVICE, "TWK"));
  await choose(first.host, assembly.addItem("Question 1"), 1);
  first.show(sectionOf(ANOTHER, "TWK"));
  await choose(first.host, assembly.addItem("Question 2"), 1);
  first.show(null);
  // Another page has nothing but what the browser kept.
  const next = showScreen(sectionOf(CIVIL_SERVICE, "TWK"));
  const chosen = () =>
    [...next.host.querySelectorAll("ol p")].map(
      ({ textContent }) => textContent,
    );
  await expect.poll(chosen).toEqual(["Question 1"]);
  next.show(sectionOf(ANOTHER, "TWK"));
  await expect.poll(chosen).toEqual(["Question 2"]);
});

/** platform/staff-interface/tests#Two sections in two tabs */
test("what two tabs choose for two sections is one draft, which each tab shows", async () => {
  hold({ content: questions(1, 2) });
  // Each has drafts of its own, as the pages of two tabs have.
  const { host: first } = showScreen(
    <Toasts>{sectionOf(CIVIL_SERVICE, "TWK")}</Toasts>,
  );
  const { host: second } = showScreen(sectionOf(CIVIL_SERVICE, "TIU"));
  const [one, two] = ["Question 1", "Question 2"];
  await shownButton(second, assembly.addItem(two));
  press(await shownButton(first, assembly.addItem(one)));
  press(buttonOf(second, assembly.addItem(two)));

  const { host: whole } = showScreen(<Template id={CIVIL_SERVICE.id} />);
  const values = () =>
    [...whole.querySelectorAll(".provatia-row-value")].map(
      ({ textContent }) => textContent,
    );
  await expect
    .poll(values)
    .toEqual([
      words.points(5, 150),
      words.points(5, 175),
      words.points(0, 225),
    ]);

  // The browser tells a page of what the pages of other tabs write.
  const other = otherTab();
  const [name = ""] = keptDrafts();
  const tell = () => {
    const kept = localStorage.getItem(name) ?? "";
    localStorage.removeItem(name);
    other.setItem(name, kept);
  };
  tell();
  await expect
    .poll(() => rowOf(first, two)?.textContent)
    .toContain(sectionWords.usedIn("Tes Intelegensia Umum"));

  // What one tab takes out, and another chooses, is not put back.
  press(buttonOf(first.querySelector("ol") ?? first, assembly.removeItem(one)));
  await shownButton(first, ENGLISH.undo);
  tell();
  press(await shownButton(second, assembly.addItem(one)));
  press(buttonOf(first, ENGLISH.undo));
  tell();
  await expect
    .poll(values)
    .toEqual([
      words.points(0, 150),
      words.points(10, 175),
      words.points(0, 225),
    ]);

  other.removeItem(name);
  await expect.poll(() => second.textContent).toContain(sectionWords.none);
  expect(values()[1]).toBe(words.points(0, 175));
});

test("what is taken out of a section is put back where it was, until something is added", async () => {
  hold({ content: questions(1, 3).toReversed() });
  const { host } = showScreen(
    <Toasts>{sectionOf(CIVIL_SERVICE, "TWK")}</Toasts>,
  );
  await choose(host, assembly.addShown(3), 3);
  const chosen = () =>
    [...host.querySelectorAll(".provatia-ordered-list-content p")].map(
      ({ textContent }) => textContent,
    );
  const inList = host.querySelector<HTMLElement>("ol") ?? host;
  const removed = assembly.removed("Question 2");
  const added = assembly.added("Question 2");
  await expect.poll(chosen).toEqual(["Question 1", "Question 2", "Question 3"]);
  press(buttonOf(inList, assembly.removeItem("Question 2")));
  await expect.poll(chosen).toEqual(["Question 1", "Question 3"]);
  expect(host.textContent).not.toContain(assembly.addedTogether(3));
  press(await shownButton(host, ENGLISH.undo));
  await expect.poll(chosen).toEqual(["Question 1", "Question 2", "Question 3"]);

  press(buttonOf(inList, assembly.removeItem("Question 2")));
  await expect.poll(() => host.textContent).toContain(removed);
  // Its row in the search offers it again, by the button that took it out.
  press(await shownButton(host, assembly.addItem("Question 2")));
  await expect.poll(chosen).toEqual(["Question 1", "Question 3", "Question 2"]);
  await expect.poll(() => host.textContent).toContain(added);
  // Taken back now, the removal would put the question in twice.
  expect(host.textContent).not.toContain(removed);
});

test("a set that has grown past the places of its section leaves none free", async () => {
  const set = (id: string, count: number, version = 1): ListedContent => ({
    ...unscored("section", `sec_${id}`, id),
    points: 9 * count,
    version,
  });
  const others = [listed(1, { points: 9 }), set("Others", 2)];
  const bank: Bank = {
    content: [set("Letters", 2), ...others],
    sets: { sec_Letters: { items: 2 }, sec_Others: { items: 2 } },
  };
  hold(bank);
  const { host, show } = showScreen(sectionOf(ENGLISH_FOR_GUIDES, "WRITING"));
  press(await shownButton(host, sectionWords.sets));
  await choose(host, assembly.addItem("Letters"), 1);

  bank.content = [set("Letters", 3, 2), ...others];
  bank.sets = { sec_Letters: { items: 3 }, sec_Others: { items: 2 } };
  show(null);
  show(sectionOf(ENGLISH_FOR_GUIDES, "WRITING"));
  await expect
    .poll(() => textOf(host, ".provatia-ordered-list-content"))
    .toContain(words.count(3));
  expect(host.textContent).toContain(sectionWords.allTaken(2));
  await expect.poll(() => rowOf(host, "Question 1")).toBeDefined();
  expect(() => buttonOf(host, assembly.addItem("Question 1"))).toThrow();
  press(buttonOf(host, sectionWords.sets));
  press(await shownButton(host, assembly.addItem("Others")));
  await expect
    .poll(() => textOf(host, "[role=alert]"))
    .toBe(sectionWords.tooLongSet("Others", 2, 0));
});

test("a test is created once however often its button is pressed, and a refusal stands at what it names", async () => {
  const bank: Bank = { content: [] };
  const requests = hold(bank);
  const shown = showScreen(null);
  const { host, show } = shown;
  await oneMissing(shown, bank);
  const others = bank.content;
  bank.content = [...others, listed(30)];
  show(sectionOf(CIVIL_SERVICE, "TWK"));
  await choose(host, assembly.addItem("Question 30"), 30);
  show(<Template id={CIVIL_SERVICE.id} />);
  await expect
    .poll(() => textOf(host, "[role=status]"))
    .toBe(`${words.missing}: ${words.theTitle}`);
  await userEvent.fill(host.querySelector("input") ?? host, " April ");

  const sent: string[] = [];
  bank.create = (body) => {
    sent.push(body);
    return refused(422, "invalid_request", [
      "/title",
      "/sections/0/questions/29",
    ]);
  };
  press(buttonOf(host, words.create));
  await expect
    .poll(
      () =>
        rowOf(host, "Tes Wawasan Kebangsaan")?.querySelector("[data-refused]")
          ?.textContent,
    )
    .toBe(words.refused("Question 30"));
  // The title stands refused until it is another.
  const titleRefused = () =>
    host.querySelector("input")?.getAttribute("aria-invalid");
  expect(titleRefused()).toBe("true");
  expect(host.textContent).toContain(words.titleRule);
  await userEvent.fill(host.querySelector("input") ?? host, " April 2027 ");
  await expect.poll(titleRefused).not.toBe("true");

  const { pathname } = window.location;
  onTestFinished(() => window.history.replaceState(null, "", pathname));
  bank.create = (body) => {
    sent.push(body);
    return Response.json({ id: "tst_1", version: 1 }, { status: 201 });
  };
  const create = buttonOf(host, words.create);
  press(create);
  press(create);
  await expect.poll(() => window.location.pathname).toBe("/item-bank/tst_1");
  expect(sent).toHaveLength(2);
  const { title, sections } = JSON.parse(sent[1] ?? "") as {
    title: string;
    sections: readonly {
      qti_identifier: string;
      questions: readonly { item: string }[];
    }[];
  };
  expect(title).toBe("April 2027");
  expect(
    sections.map(({ qti_identifier: id, questions: held }) => [
      id,
      held.length,
      held.at(-1)?.item,
    ]),
  ).toEqual([
    ["TWK", 30, "itm_30"],
    ["TIU", 35, "itm_101"],
    ["TKP", 45, "itm_201"],
  ]);
  expect(requests().at(-1)).toBe(
    `/v1/test-templates/${CIVIL_SERVICE.id}/tests`,
  );
  // Nothing is left to be created a second time.
  show(null);
  show(<Template id={CIVIL_SERVICE.id} />);
  await expect.poll(() => host.querySelector("input")?.value).toBe("");
});

/** platform/staff-interface/tests#Page of instructions among the sections */
test("a page of instructions stands in its place, with nothing to choose, and is neither missing nor sent", async () => {
  const bank: Bank = { content: questions(1, 2), templates: [WITH_PAGE] };
  hold(bank);
  const { host, show } = showScreen(<Template id={WITH_PAGE.id} />);
  await expect
    .poll(() => textOf(host, "[role=status]"))
    .toBe(
      `${words.missing}: ${words.theTitle} \u00b7 Part 1: First \u00b7 Part 3: Second`,
    );
  expect(
    [...host.querySelectorAll(".provatia-row")].map((row) => [
      row.querySelector(".provatia-row-title")?.textContent,
      row.querySelector(".provatia-row-value")?.textContent,
      row.querySelectorAll("a").length,
    ]),
  ).toEqual([
    ["Part 1: First", words.points(0, 5), 1],
    ["Part 2: Before the second", undefined, 0],
    ["Part 3: Second", words.points(0, 5), 1],
  ]);
  expect(textOf(host, "dd")).toBe(words.timeInParts(2));

  show(sectionOf(WITH_PAGE, "S1"));
  await choose(host, assembly.addItem("Question 1"), 1);
  show(sectionOf(WITH_PAGE, "S3"));
  await choose(host, assembly.addItem("Question 2"), 1);
  show(<Template id={WITH_PAGE.id} />);
  await expect.poll(() => host.querySelector("input")?.name).toBe("title");
  await userEvent.fill(host.querySelector("input") ?? host, "April");
  let sent = "";
  bank.create = (body) => {
    sent = body;
    return refused(422, "invalid_request", ["/sections/1/questions/0"]);
  };
  press(buttonOf(host, words.create));

  await expect
    .poll(() => textOf(host, "[data-refused]"))
    .toBe(words.refused("Question 2"));
  expect(host.querySelector("[data-refused]")?.closest(".provatia-row")).toBe(
    rowOf(host, "Part 3: Second"),
  );
  expect(JSON.parse(sent)).toEqual({
    title: "April",
    sections: [
      { qti_identifier: "S1", questions: [{ item: "itm_1" }] },
      { qti_identifier: "S3", questions: [{ item: "itm_2" }] },
    ],
  });
});

test("a test whose creation was not answered is not created again with what was changed since", async () => {
  const bank: Bank = {
    content: [listed(1, { points: 9 }), listed(2, { points: 9 })],
  };
  hold(bank);
  const { host, show } = showScreen(null);
  const { pathname } = window.location;
  onTestFinished(() => window.history.replaceState(null, "", pathname));
  const template: TestTemplate = {
    ...ENGLISH_FOR_GUIDES,
    parts: ENGLISH_FOR_GUIDES.parts.slice(-1),
  };
  bank.templates = [template];
  show(sectionOf(template, "WRITING"));
  await choose(host, assembly.addShown(2), 2);
  show(<Template id={template.id} />);
  await expect
    .poll(() => textOf(host, "[role=status]"))
    .toBe(`${words.missing}: ${words.theTitle}`);
  const title = () => host.querySelector("input");
  await userEvent.fill(title() ?? host, "April");
  const sent: (readonly [string, string | null | undefined])[] = [];
  bank.create = (body, key) => {
    sent.push([body, key]);
    return sent.length === 1
      ? Promise.reject(new TypeError("Failed to fetch"))
      : Response.json({ id: "tst_2", version: 1 }, { status: 201 });
  };
  press(buttonOf(host, words.create));
  await expect
    .poll(() => textOf(host, "[role=alert]"))
    .toBe(ENGLISH.unavailable);
  await userEvent.fill(title() ?? host, "May");
  press(buttonOf(host, words.create));
  await expect.poll(() => window.location.pathname).toBe("/item-bank/tst_2");
  expect(sent).toHaveLength(2);
  expect(sent[1]).toEqual(sent[0]);
  show(null);
  show(<Template id={template.id} />);
  await expect.poll(() => title()?.value).toBe("May");
});

/** platform/staff-interface/tests#Questions pasted for a section */
test("questions pasted for a section give what it asks for, and are chosen for it once they are saved", async () => {
  const saved: unknown[] = [];
  const bank: Bank = {
    content: [listed(1)],
    create: (body) => {
      saved.push(JSON.parse(body));
      const question = listed(saved.length + 1);
      bank.content = [...bank.content, question];
      return Response.json(question, { status: 201 });
    },
  };
  hold(bank);
  const { host, show } = showScreen(sectionOf(CIVIL_SERVICE, "TWK"));
  await choose(host, assembly.addItem("Question 1"), 1);
  const link = (text: string) =>
    [...host.querySelectorAll("a")].find(
      ({ textContent }) => textContent === text,
    );
  const { pathname } = window.location;
  onTestFinished(() => window.history.replaceState(null, "", pathname));
  window.history.replaceState(null, "", link(sectionWords.paste)?.href);
  show(<PasteQuestions />);
  await expect.poll(() => host.querySelector("textarea")).not.toBeNull();
  await userEvent.fill(
    host.querySelector("textarea") ?? host,
    ["1. Red?", "A. Mars", "B. Venus", "Answer: A"]
      .concat(["2. Nearest?", "A. Mercury", "B. Earth", "Answer: A"])
      .join("\n"),
  );
  press(await shownButton(host, QUESTION.paste.save(2)));

  const back = () => link(sectionWords.title("Tes Wawasan Kebangsaan"));
  await expect
    .poll(() => host.textContent)
    .toContain(sectionWords.pasted(2, "Tes Wawasan Kebangsaan"));
  expect(saved).toMatchObject([{ points: 5 }, { points: 5 }]);
  expect(back()?.getAttribute("href")).toBe(
    "/item-bank/templates/civil-service-basic-competence/sections/TWK",
  );
  show(sectionOf(CIVIL_SERVICE, "TWK"));
  await expect
    .poll(() =>
      [...host.querySelectorAll("ol p")].map(({ textContent }) => textContent),
    )
    .toEqual(["Question 1", "Question 2", "Question 3"]);
});
