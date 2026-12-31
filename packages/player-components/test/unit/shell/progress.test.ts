import { layoutFindings } from "@provatia/browser-testing/layout";
import { expect, onTestFinished, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ITEMS, movesWith } from "../../../samples/attempts.ts";
import {
  CheckAnswersEvent,
  FlagItemEvent,
  type ItemKey,
  NavigateEvent,
  type ProvatiaProgress,
} from "../../../src/index.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import type { Locale } from "../../../src/locales/locale.ts";
import { linesOf, placeInPage } from "../../placed-item.ts";
import { resizeViewport } from "../../viewport.ts";

/** A progress at `position` of `items`, the first answered, the last flagged. */
async function placed(
  position = "I2",
  items: readonly ItemKey[] = ITEMS,
): Promise<ProvatiaProgress> {
  const progress = document.createElement("provatia-progress");
  progress.items = items;
  const number = items.indexOf(position as ItemKey) + 1;
  progress.numbers = { first: number, last: number };
  progress.lastNumber = items.length;
  progress.answered = ITEMS.slice(0, 1);
  progress.flagged = ITEMS.slice(-1);
  progress.position = position as ItemKey;
  placeInPage(progress);
  await progress.updateComplete;
  return progress;
}

/** The part `part` that `progress` shows. */
function partOf(progress: ProvatiaProgress, part: string): HTMLElement {
  const found = progress.shadowRoot?.querySelector<HTMLElement>(
    `[part="${part}"]`,
  );
  if (found == null) {
    throw new Error(`the progress shows no ${part}`);
  }
  return found;
}

/** What has the focus in `progress`, by its name. */
function focused(progress: ProvatiaProgress): string | null | undefined {
  return progress.shadowRoot?.activeElement?.getAttribute("aria-label");
}

/** The text `element` shows, each run of white space read as one space. */
function textOf(element: Element): string {
  return element.textContent.replaceAll(/\s+/g, " ").trim();
}

/** Opens the list of `progress` as a candidate does, once its code is there. */
async function open(progress: ProvatiaProgress): Promise<HTMLElement> {
  partOf(progress, "place").click();
  await expect
    .poll(() => progress.shadowRoot?.querySelector('[part="list"]'))
    .not.toBeNull();
  // It takes its side as it is drawn.
  await new Promise((drawn) => requestAnimationFrame(drawn));
  return partOf(progress, "list");
}

test("the progress shows the place of the question on screen, in the locale's words and language", async () => {
  const progress = await placed();
  progress.locale = INDONESIAN;
  await progress.updateComplete;
  const place = partOf(progress, "place");
  expect(textOf(place)).toBe("2 dari 4 1 dijawab, 3 belum");
  expect(place.getAttribute("aria-label")).toBe(
    "Soal 2 dari 4, 1 dijawab, 3 belum",
  );
  expect(place.getAttribute("lang")).toBe("id");
});

/** player/shell#Questions of a second part */
test("the questions of a second part are numbered on from the first", async () => {
  const progress = await placed();
  progress.numbers = { first: 12, last: 12 };
  progress.lastNumber = 14;
  progress.firstNumber = 11;
  await progress.updateComplete;
  expect(textOf(partOf(progress, "place"))).toBe("12 of 14 1 answered, 3 not");
  const list = await open(progress);
  expect(
    [...list.querySelectorAll("li button")].map((question) =>
      question.textContent.trim(),
    ),
  ).toEqual(["11", "12", "13", "14"]);
  expect(list.querySelector("p")?.textContent.trim()).toBe("1 of 4 answered");
});

/** A progress at the second of the 40 questions of `I1`, `I2`, and `I3`. */
async function placedOfSeveral(): Promise<ProvatiaProgress> {
  const items = ["I1", "I2", "I3"] as ItemKey[];
  const progress = await placed("I2", items);
  progress.numbers = { first: 11, last: 20 };
  progress.lastNumber = 40;
  progress.answered = items.slice(0, 2);
  progress.flagged = items.slice(1, 2);
  progress.questions = {
    I1: { count: 10, answered: 10 },
    I2: { count: 10, answered: 3 },
    I3: { count: 20, answered: 0 },
  };
  await progress.updateComplete;
  return progress;
}

/**
 * The test of interpretation INT-124 of the conformance suite.
 * player/shell#Place of an item of ten questions
 */
test("an item of several questions is shown with the numbers of its first and last, and counted as them", async () => {
  const progress = await placedOfSeveral();
  const place = partOf(progress, "place");
  expect(textOf(place)).toBe("11 to 20 of 40 13 answered, 27 not");
  expect(place.getAttribute("aria-label")).toBe(
    "Questions 11 to 20 of 40, 13 answered, 27 not",
  );
  progress.locale = INDONESIAN;
  await progress.updateComplete;
  expect(place.getAttribute("aria-label")).toBe(
    "Soal 11 sampai 20 dari 40, 13 dijawab, 27 belum",
  );
});

/** player/shell#Item answered in part */
test("the list holds an item of several questions once, with how many are answered while some are not", async () => {
  const list = await open(await placedOfSeveral());
  const questions = [...list.querySelectorAll("li button")];
  expect(
    questions.map((question) => [
      textOf(question),
      question.getAttribute("aria-label"),
      question.hasAttribute("data-answered"),
      getComputedStyle(question, "::after").content,
    ]),
  ).toEqual([
    ["1 to 10", "Questions 1 to 10, answered", true, '""'],
    [
      "11 to 20",
      "Questions 11 to 20, 3 of 10 answered, flagged",
      false,
      '"3/10"',
    ],
    ["21 to 40", "Questions 21 to 40, not answered", false, "none"],
  ]);
  expect(list.querySelector("p")?.textContent.trim()).toBe("13 of 40 answered");
});

test("the arrow keys reach the nearest question of the next row, where an item of several is wider", async () => {
  const items = Array.from({ length: 20 }, (_, index) => `Q${index}`);
  const progress = await placed("Q0", items as ItemKey[]);
  progress.questions = { Q1: { count: 10, answered: 0 } };
  await progress.updateComplete;
  const list = await open(progress);
  const buttons = [...list.querySelectorAll<HTMLElement>("li button")];
  const [first] = buttons;
  const below = buttons.find(
    ({ offsetLeft, offsetTop }) =>
      offsetLeft === first?.offsetLeft && offsetTop > first.offsetTop,
  );
  await expect.poll(() => focused(progress)).toContain("Question 1,");
  await userEvent.keyboard("{ArrowDown}");
  expect(focused(progress)).toBe(below?.getAttribute("aria-label"));
});

/** player/shell#Question of a linear part */
test("in a linear test part, which has no items to move to, the numbers are text, with no list, no count, and no flag", async () => {
  const progress = await placed("I5", []);
  progress.numbers = { first: 5, last: 5 };
  progress.lastNumber = 100;
  await progress.updateComplete;
  expect(textOf(partOf(progress, "numbers"))).toBe("5 of 100");
  progress.numbers = { first: 11, last: 20 };
  progress.locale = INDONESIAN;
  await progress.updateComplete;
  const numbers = partOf(progress, "numbers");
  expect([textOf(numbers), numbers.lang]).toEqual([
    "11 sampai 20 dari 100",
    "id",
  ]);
  expect(progress.shadowRoot?.querySelector("button")).toBeNull();
});

/** player/shell#Question of a part whose length is open */
test("while no last question is known, the place is the question's number alone, also over a list", async () => {
  const linear = await placed("I5", []);
  linear.numbers = { first: 5, last: 5 };
  linear.lastNumber = undefined;
  await linear.updateComplete;
  expect(textOf(partOf(linear, "numbers"))).toBe("Question 5");
  const listed = await placed();
  listed.lastNumber = undefined;
  listed.locale = INDONESIAN;
  await listed.updateComplete;
  const place = partOf(listed, "place");
  expect(textOf(place)).toBe("Soal 2 1 dijawab, 3 belum");
  expect(place.getAttribute("aria-label")).toBe("Soal 2, 1 dijawab, 3 belum");
});

test("the progress shows nothing before the numbers of the question on screen are given", async () => {
  const progress = await placed();
  progress.numbers = undefined;
  await progress.updateComplete;
  expect(progress.shadowRoot?.childElementCount).toBe(0);
});

test("the list says of each question, in words, whether it is answered and flagged, and which is on screen", async () => {
  const progress = await placed();
  const list = await open(progress);
  const questions = [...list.querySelectorAll("li button")];
  expect(
    questions.map((question) => question.getAttribute("aria-label")),
  ).toEqual([
    "Question 1, answered",
    "Question 2, not answered",
    "Question 3, not answered",
    "Question 4, not answered, flagged",
  ]);
  expect(
    questions.map((question) => question.getAttribute("aria-current")),
  ).toEqual([null, "true", null, null]);
  expect(list.querySelector("p")?.textContent.trim()).toBe("1 of 4 answered");
});

/** player/shell#Chosen option in the list */
test("the list shows beside an answered question the label of its choice, and names the question with it", async () => {
  const progress = await placed("I4");
  progress.answered = ITEMS.slice(0, 3);
  progress.chosenLabels = { I2: ["B"], I3: ["A", "C"] };
  await progress.updateComplete;
  const list = await open(progress);
  const [, second, third] = list.querySelectorAll("li button");
  expect(
    [second, third].map((question) => [
      question && textOf(question),
      question && getComputedStyle(question, "::after").content,
    ]),
  ).toEqual([
    ["2", '"B"'],
    ["3", '"A,C"'],
  ]);
  expect(
    [second, third].map((question) => question?.getAttribute("aria-label")),
  ).toEqual([
    "Question 2, answered with B",
    "Question 3, answered with A and C",
  ]);
  progress.locale = INDONESIAN;
  await progress.updateComplete;
  expect(second?.getAttribute("aria-label")).toBe(
    "Soal 2, sudah dijawab dengan B",
  );
});

/** player/shell#Answer without a label */
test("the list says that a question answered without a label is answered, and shows no label", async () => {
  const progress = await placed("I4");
  progress.answered = ITEMS.slice(0, 3);
  progress.chosenLabels = { I2: ["B"] };
  await progress.updateComplete;
  const list = await open(progress);
  const third = list.querySelectorAll("li button")[2];
  expect([third && textOf(third), third?.getAttribute("aria-label")]).toEqual([
    "3",
    "Question 3, answered",
  ]);
});

test("a question chosen in the list is asked for, and the page before the end by the control under them, each closing the list", async () => {
  const progress = await placed();
  const asked: unknown[] = [];
  progress.addEventListener(NavigateEvent.type, ({ move }) => asked.push(move));
  progress.addEventListener(CheckAnswersEvent.type, () => asked.push("check"));
  for (const control of ['[data-item="I3"]', '[part="check"]']) {
    (await open(progress)).querySelector<HTMLElement>(control)?.click();
    await progress.updateComplete;
    expect(progress.shadowRoot?.querySelector('[part="list"]')).toBeNull();
  }
  expect(asked).toEqual([{ move: "item", item: "I3" }, "check"]);
});

/** player/shell#List by the keyboard */
test("the list takes the focus at the question on screen, the arrow keys move it, and Escape gives it back", async () => {
  const progress = await placed();
  partOf(progress, "place").focus();
  await userEvent.keyboard("{Enter}");
  await expect.poll(() => focused(progress)).toContain("Question 2");
  await userEvent.keyboard("{ArrowRight}");
  expect(focused(progress)).toContain("Question 3");
  await userEvent.keyboard("{ArrowLeft}{ArrowLeft}{ArrowLeft}");
  expect(focused(progress)).toContain("Question 1");
  // However many questions there are, the way on is one key away.
  await userEvent.keyboard("{Tab}");
  expect(progress.shadowRoot?.activeElement?.getAttribute("part")).toBe(
    "check",
  );
  await userEvent.keyboard("{Escape}");
  expect(focused(progress)).toBe("Question 2 of 4, 1 answered, 3 not");
  await progress.updateComplete;
  expect(progress.shadowRoot?.querySelector('[part="list"]')).toBeNull();
});

/** player/accessibility#Question chosen from the list over a slow network */
test("a question chosen in the list by the keyboard leaves the focus on what opened it, where the same key does nothing at once", async () => {
  const progress = await placed();
  partOf(progress, "place").focus();
  await userEvent.keyboard("{Enter}");
  await expect.poll(() => focused(progress)).toContain("Question 2");
  await userEvent.keyboard("{ArrowRight}{Enter}{Enter}");
  expect(focused(progress)).toBe("Question 2 of 4, 1 answered, 3 not");
  await progress.updateComplete;
  expect(progress.shadowRoot?.querySelector('[part="list"]')).toBeNull();
});

/** player/shell#List no longer wanted */
test("Escape before the list is there takes back that it was asked for", async () => {
  const progress = await placed();
  const place = partOf(progress, "place");
  place.focus();
  place.click();
  place.dispatchEvent(
    new KeyboardEvent("keydown", {
      key: "Escape",
      bubbles: true,
      composed: true,
    }),
  );
  // The list's code is there by now, as for any other that asks for it.
  await import("../../../src/shell/question-list.ts");
  await progress.updateComplete;
  expect(progress.shadowRoot?.querySelector('[part="list"]')).toBeNull();
  await open(progress);
});

test("the arrow keys move the focus by rows up and down, and the other way round in a page written right to left", async () => {
  const items = Array.from({ length: 20 }, (_, index) => `Q${index}`);
  const progress = await placed("Q0", items as ItemKey[]);
  progress.dir = "rtl";
  const list = await open(progress);
  const [first, ...rest] = [...list.querySelectorAll<HTMLElement>("li button")];
  const row =
    1 +
    rest.filter((question) => question.offsetTop === first?.offsetTop).length;
  expect(row).toBeGreaterThan(1);
  await expect.poll(() => focused(progress)).toContain("Question 1,");
  await userEvent.keyboard("{ArrowDown}");
  expect(focused(progress)).toContain(`Question ${row + 1},`);
  await userEvent.keyboard("{ArrowUp}{ArrowLeft}");
  expect(focused(progress)).toContain("Question 2,");
});

test("the list opens above the progress, and below it where there is no room above", async () => {
  const progress = await placed();
  // Positioned, as the navigation that holds it, at the top of the page.
  progress.style.position = "relative";
  const below = await open(progress);
  const place = () => partOf(progress, "place").getBoundingClientRect();
  expect(below.getBoundingClientRect().top).toBeGreaterThan(place().bottom);
  partOf(progress, "place").click();
  await progress.updateComplete;
  progress.style.marginTop = "600px";
  const above = await open(progress);
  expect(above.getBoundingClientRect().bottom).toBeLessThan(place().top);
});

test("a press elsewhere closes the list", async () => {
  const progress = await placed();
  await open(progress);
  document.body.dispatchEvent(
    new PointerEvent("pointerdown", { bubbles: true }),
  );
  await progress.updateComplete;
  expect(progress.shadowRoot?.querySelector('[part="list"]')).toBeNull();
});

test("the flag asks to flag the question on screen, or to take its flag off, and tells which it has", async () => {
  const progress = await placed();
  const asked: unknown[] = [];
  progress.addEventListener(FlagItemEvent.type, ({ item, isFlagged }) =>
    asked.push([item, isFlagged]),
  );
  const flag = partOf(progress, "flag");
  expect(flag.getAttribute("aria-pressed")).toBe("false");
  flag.click();
  progress.flagged = ["I2"] as ItemKey[];
  await progress.updateComplete;
  expect(flag.getAttribute("aria-pressed")).toBe("true");
  flag.click();
  expect(asked).toEqual([
    ["I2", true],
    ["I2", false],
  ]);
});

test("the list opens while a move is in progress, and asks for nothing", async () => {
  const progress = await placed();
  progress.busy = true;
  const asked: Event[] = [];
  progress.addEventListener(NavigateEvent.type, (event) => asked.push(event));
  (await open(progress))
    .querySelector<HTMLElement>('[data-item="I3"]')
    ?.click();
  expect(asked).toEqual([]);
});

/** The items of a test part of `count`, `I1` to `I<count>`. */
function itemsOf(count: number): ItemKey[] {
  return Array.from(
    { length: count },
    (_, index) => `I${String(index + 1)}` as ItemKey,
  );
}

/** player/shell#Count beside the question */
test("beside the place, the progress counts the questions answered and those not, as the answers change", async () => {
  const items = itemsOf(10);
  const progress = await placed("I4", items);
  progress.answered = items.slice(0, 3);
  await progress.updateComplete;
  const place = partOf(progress, "place");
  expect(textOf(place)).toBe("4 of 10 3 answered, 7 not");
  expect(place.getAttribute("aria-label")).toBe(
    "Question 4 of 10, 3 answered, 7 not",
  );
  progress.answered = items.slice(0, 4);
  await progress.updateComplete;
  expect(textOf(partOf(progress, "tally"))).toBe("4 answered, 6 not");
});

/** player/shell#Page of instructions in the list */
test("an item that holds no interaction is counted neither way, and listed as neither answered nor not", async () => {
  const items = itemsOf(11);
  const progress = await placed("I5", items);
  progress.withoutInteraction = items.slice(0, 1);
  progress.answered = items.slice(1, 4);
  progress.flagged = [];
  await progress.updateComplete;
  expect(textOf(partOf(progress, "tally"))).toBe("3 answered, 7 not");
  const list = await open(progress);
  const [instructions, first] = list.querySelectorAll("li button");
  expect([
    instructions?.getAttribute("aria-label"),
    instructions?.hasAttribute("data-answered"),
    first?.getAttribute("aria-label"),
  ]).toEqual(["Question 1", false, "Question 2, answered"]);
  expect(list.querySelector("p")?.textContent.trim()).toBe("3 of 10 answered");
});

/**
 * The test of interpretation INT-124 of the conformance suite for an item that
 * stands for no question.
 * player/shell#Page of instructions with a title
 */
test("an item of no question is named by its title, counted nowhere, and gives its number to the next", async () => {
  const items = itemsOf(4);
  const progress = await placed("I1", items);
  progress.numbers = undefined;
  progress.lastNumber = undefined;
  progress.titles = { I1: "Petunjuk" };
  progress.answered = items.slice(1, 2);
  progress.flagged = [];
  await progress.updateComplete;
  const place = partOf(progress, "place");
  expect(textOf(place)).toBe("Petunjuk 1 answered, 2 not");
  expect(place.getAttribute("aria-label")).toBe("Petunjuk, 1 answered, 2 not");
  const list = await open(progress);
  expect(
    [...list.querySelectorAll("li button")].map((question) => [
      textOf(question),
      question.getAttribute("aria-label"),
    ]),
  ).toEqual([
    ["Petunjuk", "Petunjuk"],
    ["1", "Question 1, answered"],
    ["2", "Question 2, not answered"],
    ["3", "Question 3, not answered"],
  ]);
  expect(list.querySelector("p")?.textContent.trim()).toBe("1 of 3 answered");
});

test("a page of no question in a linear part shows its title alone", async () => {
  const progress = await placed("I1", []);
  progress.numbers = undefined;
  progress.lastNumber = undefined;
  progress.titles = { I1: "Petunjuk" };
  await progress.updateComplete;
  expect(textOf(partOf(progress, "numbers"))).toBe("Petunjuk");
});

/**
 * The moves and the progress of 120 questions, 57 of them answered, at an
 * item of the ten from 101 to 110, as a player shows them on a screen 320
 * pixels wide, 20 of them on each side of the moves, in `locale`.
 */
async function placedNarrow(locale: Locale, hasNext: boolean) {
  await resizeViewport(320, 640);
  const items = itemsOf(111);
  const position = "I101" as ItemKey;
  const progress = document.createElement("provatia-progress");
  progress.items = items;
  progress.answered = items.slice(0, 57);
  progress.questions = { [position]: { count: 10, answered: 0 } };
  progress.position = position;
  progress.numbers = { first: 101, last: 110 };
  progress.lastNumber = 120;
  progress.locale = locale;
  const navigation = document.createElement("provatia-navigation");
  navigation.setAttribute("style", "width: 280px");
  navigation.locale = locale;
  navigation.moves = movesWith({ next: hasNext, previous: true });
  navigation.append(progress);
  placeInPage(navigation);
  await navigation.updateComplete;
  await progress.updateComplete;
  const controls = [
    navigation.shadowRoot?.querySelector('[part="previous"]'),
    partOf(progress, "place"),
    partOf(progress, "flag"),
    navigation.shadowRoot?.querySelector(".side:last-child button"),
  ].map((control) => {
    if (control == null) {
      throw new Error("a move is missing");
    }
    return control.getBoundingClientRect();
  });
  return { progress, controls };
}

/** player/shell#Count on a narrow screen */
test.each([
  ["English", ENGLISH, true],
  ["English, at the last question", ENGLISH, false],
  ["Indonesian", INDONESIAN, true],
  ["Indonesian, at the last question", INDONESIAN, false],
] as const)(
  "%s: on a screen 320 pixels wide, the moves keep one line, and the numbers and the count stand whole and over no control, also with text at 200%%",
  async (_, locale, hasNext) => {
    const { progress, controls } = await placedNarrow(locale, hasNext);
    const middles = controls.map(({ top, height }) => top + height / 2);
    expect(Math.max(...middles) - Math.min(...middles)).toBeLessThan(1);
    expect(textOf(partOf(progress, "tally"))).toBe(
      locale.strings.progress.tally(57, 63),
    );
    await open(progress);
    expect(layoutFindings()).toEqual([]);
    const { style } = document.documentElement;
    onTestFinished(() => {
      style.fontSize = "";
    });
    style.fontSize = "200%";
    expect(layoutFindings()).toEqual([]);
  },
);

test("beside a long title, the word of the flag stays whole, and lies over nothing, at any width, with text at 200%", async () => {
  const { progress } = await placedNarrow(INDONESIAN, true);
  const navigation = progress.parentElement;
  progress.numbers = undefined;
  progress.lastNumber = undefined;
  progress.titles = { I101: "Mempertanggungjawabkan pilihan" };
  await progress.updateComplete;
  const { style } = document.documentElement;
  onTestFinished(() => {
    style.fontSize = "";
  });
  style.fontSize = "200%";
  await resizeViewport(1280, 640);
  for (let width = 280; width <= 1240; width += 40) {
    navigation?.setAttribute("style", `width: ${String(width)}px`);
    expect(layoutFindings(), String(width)).toEqual([]);
    expect(linesOf(progress, "Tandai"), String(width)).toBe(1);
  }
});

test("lists given anew that hold the same, as with each second of a time limit, draw nothing again", async () => {
  const progress = await placed();
  progress.items = [...ITEMS];
  progress.answered = ITEMS.slice(0, 1);
  progress.flagged = ITEMS.slice(-1);
  expect(progress.isUpdatePending).toBe(false);
  progress.answered = ITEMS;
  expect(progress.isUpdatePending).toBe(true);
});

test("the outline of the flag that stands is drawn in the ink of its word, since the button is not filled", async () => {
  const progress = await placed("I4");
  const flag = partOf(progress, "flag");
  expect(flag.getAttribute("aria-pressed")).toBe("true");
  const icon = flag.querySelector("svg");
  expect(icon && getComputedStyle(icon).stroke).toBe(
    getComputedStyle(flag).color,
  );
});

test("the name of an item of several questions holds the words its control shows, for a person who says them", async () => {
  const progress = await placedOfSeveral();
  for (const locale of [ENGLISH, INDONESIAN]) {
    progress.locale = locale;
    await progress.updateComplete;
    const list = await open(progress);
    for (const question of list.querySelectorAll("li button")) {
      expect(question.getAttribute("aria-label")).toContain(textOf(question));
    }
    await userEvent.keyboard("{Escape}");
  }
});
