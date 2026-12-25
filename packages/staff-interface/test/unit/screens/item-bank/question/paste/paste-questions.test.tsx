/** The page of pasted questions. */
import { useState } from "react";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH as COMMON } from "../../../../../../src/locales/english.ts";
import { INDONESIAN as COMMON_IN_INDONESIAN } from "../../../../../../src/locales/indonesian.ts";
import { itemBankStrings } from "../../../../../../src/locales/item-bank/strings.ts";
import { LocaleContext } from "../../../../../../src/locales/localization.tsx";
import { newTestStrings } from "../../../../../../src/locales/new-test/strings.ts";
import { ENGLISH } from "../../../../../../src/locales/question/english.ts";
import { INDONESIAN } from "../../../../../../src/locales/question/indonesian.ts";
import { questionStrings } from "../../../../../../src/locales/question/strings.ts";
import { usePath } from "../../../../../../src/navigation/routing.tsx";
import { PasteQuestions } from "../../../../../../src/screens/item-bank/question/paste/paste-questions.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  press,
  showScreen,
} from "../../../../../support.tsx";

await questionStrings.load("en");
await questionStrings.load("id");
await itemBankStrings.load("id");
await newTestStrings.load("id");

const { paste: words } = ENGLISH;

/** The page, until a link of it was followed. */
function UntilLeft() {
  const path = usePath();
  const [first] = useState(path);
  return path === first ? <PasteQuestions /> : null;
}

/** The page as a browser shows it whose interface is in `language`. */
function pageIn(language: "en" | "id") {
  return (
    <LocaleContext
      value={{
        language,
        strings: language === "en" ? COMMON : COMMON_IN_INDONESIAN,
      }}
    >
      <main>
        <UntilLeft />
      </main>
    </LocaleContext>
  );
}

/** The page, in a browser that Ani has just opened. */
function open(language: "en" | "id" = "en") {
  const { host, show } = showScreen(pageIn(language));
  const field = host.querySelector("textarea");
  if (field === null) {
    throw new Error("the page has no field for the questions");
  }
  return { host, field, show };
}

/** Pastes `text`, copied beside `html`, into `field`. */
function paste(field: HTMLTextAreaElement, text: string, html = ""): void {
  field.focus();
  const clipboardData = new DataTransfer();
  clipboardData.setData("text/plain", text);
  clipboardData.setData("text/html", html);
  const isLeft = field.dispatchEvent(
    new ClipboardEvent("paste", {
      clipboardData,
      bubbles: true,
      cancelable: true,
    }),
  );
  if (isLeft) {
    // What the browser does with a paste that nobody took.
    field.setRangeText(text);
    field.dispatchEvent(new InputEvent("input", { bubbles: true }));
  }
}

/** The titles of the rows of `host`, each with what is said of it. */
function rowsOf(host: HTMLElement): readonly (readonly string[])[] {
  return [...host.querySelectorAll(".provatia-row")].map((row) => [
    row.querySelector(".provatia-row-title")?.textContent ?? "",
    row.querySelector(".provatia-row-note")?.textContent ?? "",
  ]);
}

/**
 * Answers each question sent with the item it is stored as, once each key,
 * and keeps what each item is filed under.
 */
function bank(fails: (count: number) => boolean = () => false) {
  const stored = new Map<string, unknown>();
  const filed: unknown[] = [];
  let count = 0;
  answerRequests((path, body) => {
    if (path === "/v1/topics") {
      return { data: [] };
    }
    if (path === "/v1/passages/stm_1") {
      return {
        id: "stm_1",
        version: 2,
        root: "root_7",
        path: "stimuli/rivers.xml",
        passage: { title: "The rivers of Mars", language: "en", text: "" },
      };
    }
    if (path.startsWith("/v1/content/itm_")) {
      filed.push(...(body === undefined ? [] : [JSON.parse(body) as unknown]));
      return {};
    }
    expect(path).toBe("/v1/questions");
    count += 1;
    if (fails(count)) {
      throw new TypeError("the network is gone");
    }
    const text = body ?? "";
    stored.set(text, JSON.parse(text));
    return Response.json(
      { id: `itm_${String(stored.size)}`, version: 1, question: {} },
      { status: 201 },
    );
  });
  return { stored, filed, count: () => count };
}

const THREE = [
  "1. Which planet is red?",
  "A. Venus",
  "B. Mars",
  "Answer: B",
  "2. Which is this?",
  "A. Earth",
  "B. Saturn",
  "Answer: B",
  "3. Which is nearest the Sun?",
  "A. Mercury",
  "B. Earth",
].join("\n");

/** platform/staff-interface#Three questions, one without an answer */
test("three questions are shown as they were read, and saved once the right option of the one without an answer is chosen", async () => {
  const { stored, count } = bank();
  const { host, field } = open();
  expect(host.textContent).toContain(words.purpose);
  paste(field, THREE);
  await expect
    .poll(() => rowsOf(host))
    .toEqual([
      ["Which planet is red?", "2 options \u00b7 B is right: Mars"],
      ["Which is this?", "2 options \u00b7 B is right: Saturn"],
      ["Which is nearest the Sun?", `2 options \u00b7 ${words.noAnswer}`],
    ]);

  expect(host.querySelector("[role=status]")?.textContent).toBe(words.found(3));

  press(buttonOf(host, words.save(3)));
  await drawn();
  const choice = host.querySelector<HTMLElement>("select[aria-invalid]");
  expect(document.activeElement).toBe(choice);
  expect(count()).toBe(0);
  await userEvent.selectOptions(choice ?? host, "A");
  press(buttonOf(host, words.save(3)));
  await expect
    .poll(() => host.querySelector("h1")?.textContent)
    .toBe(words.done(3));
  expect([...stored.values()]).toMatchObject([
    { text: "<p>Which planet is red?</p>", right: "B", language: "en" },
    { text: "<p>Which is this?</p>", right: "B" },
    { text: "<p>Which is nearest the Sun?</p>", right: "A" },
  ]);
  expect(
    [...host.querySelectorAll(".provatia-row a")].map((link) =>
      link.getAttribute("href"),
    ),
  ).toEqual(["/item-bank/itm_1", "/item-bank/itm_2", "/item-bank/itm_3"]);
  // The page forgets the draft once it has shown what was saved.
  await expect.poll(() => Object.keys(localStorage)).toEqual([]);
});

/** platform/staff-interface#Explanation of a question without an answer line */
test("an explanation is shown with its question before that is saved, and saved with it", async () => {
  const { stored } = bank();
  const { host, field } = open();
  paste(
    field,
    [
      ...["1. Which is red?", "A. Venus", "B. Mars"],
      ...["Explanation: Its dust is <rust>,", "", "and much of it."],
      ...["2. Which is nearer?", "A. Venus", "B. Mars"],
      ...["Answer: A5 B1", "Explanation: By far."],
    ].join("\n"),
  );
  const explained = (text: string) => `${ENGLISH.explanation}: ${text}`;
  await expect
    .poll(() =>
      [...host.querySelectorAll(".provatia-row-note p")].map(
        ({ textContent }) => textContent,
      ),
    )
    .toEqual([
      explained("Its dust is <rust>,\nand much of it."),
      explained("By far."),
    ]);
  await userEvent.selectOptions(
    host.querySelector(".provatia-row select") ?? host,
    "B",
  );
  press(buttonOf(host, words.save(2)));
  await expect
    .poll(() => [...stored.values()])
    .toMatchObject([
      {
        right: "B",
        explanation: "<p>Its dust is &lt;rust&gt;,</p><p>and much of it.</p>",
      },
      { right: "A", explanation: "<p>By far.</p>" },
    ]);
});

/** platform/staff-interface#Saving interrupted */
test("saving again after the network failed, in a browser that was killed, repeats none of the questions saved", async () => {
  const all = Array.from({ length: 100 }, (_, index) =>
    [
      `${String(index + 1)}. What is ${String(index)} + 1?`,
      `A. ${String(index)}`,
      `B. ${String(index + 1)}`,
      "Answer: B",
    ].join("\n"),
  ).join("\n");
  const { stored, count } = bank((sent) => sent === 41);
  const { host, field } = open();
  paste(field, all);
  await expect.poll(() => host.textContent).toContain(words.found(100));
  await expect
    .poll(() => (buttonOf(host, words.save(100)) as HTMLButtonElement).disabled)
    .toBe(false);
  press(buttonOf(host, words.save(100)));
  await expect
    .poll(() => host.textContent, { timeout: 20_000 })
    .toContain(words.keptOf(40, 100));
  expect(host.querySelector("[role=alert]")).not.toBeNull();

  const again = open().host;
  expect(again.textContent).toContain(COMMON.restored);
  press(buttonOf(again, words.saveOthers(60)));
  await expect
    .poll(() => again.querySelector("h1")?.textContent, { timeout: 20_000 })
    .toBe(words.done(100));
  expect(stored.size).toBe(100);
  expect(count()).toBe(101);
});

test("what a paste leaves out stands in the text, and beside its question", async () => {
  const { host, field } = open();
  paste(
    field,
    THREE,
    `<p>1. Which planet is red?</p><p>A. Venus</p><p>B. Mars</p><p>Answer: B</p><p>2. Which is this?</p><p><img src="file:///a.png"></p><p>A. Earth</p>`,
  );
  await expect.poll(() => field.value).toContain("Which is this? [picture]\n");
  await expect
    .poll(() => rowsOf(host)[1]?.[1])
    .toContain(words.leftOut.picture);
});

/** {@link THREE} as a word processor copies it with a picture and a formula. */
const WITH_LOSSES = `<p>1. Which planet is red?</p><p>A. Venus</p><p>B. Mars</p><p>Answer: B</p>
<p>2. Which is this?</p><p><img src="file:///a.png"></p><p>A. Earth</p><p>B. Saturn</p><p>Answer: B</p>
<p>3. Which is nearest the Sun?</p><p>A. Mercury <math><mi></mi></math></p><p>B. Earth</p>`;

test("no mark of what was left out reaches a saved question, whatever the language of the interface was at the paste and is at the save", async () => {
  for (const [pastedIn, savedIn] of [
    ["en", "en"],
    ["id", "id"],
    ["en", "id"],
    ["id", "en"],
  ] as const) {
    localStorage.clear();
    const { stored } = bank();
    const { host, field, show } = open(pastedIn);
    const marks = (pastedIn === "en" ? ENGLISH : INDONESIAN).paste.marks;
    const inSaving = (savedIn === "en" ? ENGLISH : INDONESIAN).paste;
    paste(field, `${THREE}\nAnswer: A`, WITH_LOSSES);
    await expect.poll(() => field.value).toContain(marks.picture);
    expect(field.value).toContain(marks.formula);
    show(pageIn(savedIn));
    await expect.poll(() => host.textContent).toContain(inSaving.found(3));
    expect(rowsOf(host)[1]?.[1]).toContain(inSaving.leftOut.picture);
    press(buttonOf(host, inSaving.save(3)));
    await expect
      .poll(() => host.querySelector("h1")?.textContent)
      .toBe(inSaving.done(3));
    expect(stored.size).toBe(3);
    const sent = [...stored.keys()].join("\n");
    for (const mark of [ENGLISH, INDONESIAN].flatMap(({ paste: { marks } }) =>
      Object.values(marks),
    )) {
      expect(sent).not.toContain(mark);
    }
  }
});

test("a mark an author typed is named as left out, and any other word in brackets is kept", async () => {
  const { stored } = bank();
  const { host, field } = open();
  paste(
    field,
    "1. Look at the [Picture] and the [map]. Where is it?\nA. Here\nB. There\nAnswer: A",
  );
  await expect.poll(() => rowsOf(host).length).toBe(1);
  expect(rowsOf(host)[0]?.[1]).toContain(words.leftOut.picture);
  press(buttonOf(host, words.save(1)));
  await expect.poll(() => host.textContent).toContain(words.losses);
  expect([...stored.values()]).toMatchObject([
    { text: "<p>Look at the and the [map]. Where is it?</p>" },
  ]);
});

/** The links of the questions saved without something, in `host`. */
function lossesOf(host: HTMLElement): readonly HTMLAnchorElement[] {
  const section = [...host.querySelectorAll("section")].find(
    (each) => each.querySelector("h2")?.textContent === words.losses,
  );
  return [...(section?.querySelectorAll("a") ?? [])];
}

/** platform/staff-interface#A picture that was left out is not forgotten */
test("a question saved without its picture stays in the list, in a browser opened again too, until it was opened or put aside", async () => {
  bank();
  const { host, field } = open();
  paste(field, `${THREE}\nAnswer: A`, WITH_LOSSES);
  await expect.poll(() => host.textContent).toContain(words.found(3));
  press(buttonOf(host, words.save(3)));
  await expect
    .poll(() => host.querySelector("h1")?.textContent)
    .toBe(words.done(3));
  expect(lossesOf(host).map(({ textContent }) => textContent)).toEqual([
    "Which is this?",
    "Which is nearest the Sun?",
  ]);

  const again = open().host;
  const [first] = lossesOf(again);
  expect(first?.getAttribute("href")).toBe("/item-bank/itm_2/revision");
  expect(again.textContent).toContain(words.leftOut.picture);
  const { href } = window.location;
  first?.click();
  await expect.poll(() => again.textContent).toBe("");
  window.history.replaceState(null, "", href);

  const later = open().host;
  expect(lossesOf(later).map(({ textContent }) => textContent)).toEqual([
    "Which is nearest the Sun?",
  ]);
  const putAside = buttonOf(
    later,
    words.putAsideOf("Which is nearest the Sun?"),
  );
  putAside.focus();
  press(putAside);
  await drawn();
  expect(lossesOf(later)).toEqual([]);
  expect(document.activeElement?.localName).toBe("h1");
  expect(lossesOf(open().host)).toEqual([]);
  expect(Object.keys(localStorage)).toEqual([]);
});

test("a question saved without its picture is in the list though the saving after it failed", async () => {
  bank((sent) => sent === 3);
  const { host, field } = open();
  paste(field, `${THREE}\nAnswer: A`, WITH_LOSSES);
  await expect.poll(() => host.textContent).toContain(words.found(3));
  press(buttonOf(host, words.save(3)));
  await expect.poll(() => host.textContent).toContain(words.keptOf(2, 3));
  expect(lossesOf(open().host).map(({ textContent }) => textContent)).toEqual([
    "Which is this?",
  ]);
});

test("a page that is left saves no more questions, and one returned to saves the others", async () => {
  const { stored, count } = bank();
  const { host, field, show } = open();
  paste(field, `${THREE}\nAnswer: A`, WITH_LOSSES);
  await expect.poll(() => host.textContent).toContain(words.found(3));
  press(buttonOf(host, words.save(3)));
  await expect.poll(() => field.closest("[inert]")).not.toBeNull();
  await expect.poll(count).toBe(1);
  show(null);
  await drawn();
  await drawn();
  const sent = count();
  expect(sent).toBeLessThan(3);

  const { host: again } = open();
  const save = [...again.querySelectorAll("button")].at(-1);
  if (save === undefined) {
    throw new Error("the page has no button that saves");
  }
  press(save);
  await expect
    .poll(() => again.querySelector("h1")?.textContent)
    .toBe(words.done(3));
  expect(stored.size).toBe(3);
  expect(lossesOf(again)).toHaveLength(2);
});

test("questions pasted under a topic are each filed there, and one whose topic was refused is sent again under its key", async () => {
  const filed: unknown[] = [];
  const keys: (string | null)[] = [];
  const fetching = vi
    .spyOn(window, "fetch")
    .mockImplementation((input, init) => {
      const { pathname } = new URL(
        input instanceof Request ? input.url : input,
        window.location.href,
      );
      if (pathname === "/v1/questions") {
        const key = new Headers(init?.headers).get("Idempotency-Key");
        keys.push(key);
        const number = [...new Set(keys)].indexOf(key) + 1;
        return Promise.resolve(
          Response.json(
            { id: `itm_${String(number)}`, version: 1 },
            { status: 201 },
          ),
        );
      }
      if (init?.method === "PATCH") {
        filed.push([pathname, JSON.parse(init.body as string)]);
        if (filed.length === 1) {
          return Promise.reject(new TypeError("the network is gone"));
        }
      }
      return Promise.resolve(Response.json({ data: [] }));
    });
  onTestFinished(() => {
    fetching.mockRestore();
  });
  const { host, field } = open();
  paste(field, THREE.split("\n").slice(0, 8).join("\n"));
  const topic = host.querySelector<HTMLInputElement>("[name=topic]");
  await userEvent.fill(topic ?? host, "Planets");
  press(buttonOf(host, words.save(2)));
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBeTruthy();
  press(buttonOf(host, words.save(2)));
  await expect.poll(() => host.textContent).toContain(words.done(2));
  const planets = { topic: "Planets" };
  expect(filed).toEqual([
    ["/v1/content/itm_1", planets],
    ["/v1/content/itm_1", planets],
    ["/v1/content/itm_2", planets],
  ]);
  expect(keys[0]).toBe(keys[1]);
  expect(new Set(keys).size).toBe(2);
});

/** The field of `host` whose accessible name is `label`. */
function fieldOf(host: HTMLElement, label: string): HTMLInputElement {
  const named = [...host.querySelectorAll("label")].find(
    ({ textContent }) => textContent === label,
  );
  if (!(named?.control instanceof HTMLInputElement)) {
    throw new Error(`the page has no field "${label}"`);
  }
  return named.control;
}

/** platform/staff-interface#Thirty questions of five points */
test("the points and the topic entered once are those of every question", async () => {
  const { stored, filed } = bank();
  const { host, field } = open();
  const text = Array.from(
    { length: 30 },
    (_, index) =>
      `${String(index + 1)}. Is this year ${String(index)}?\nA. Yes\nB. No\nAnswer: A`,
  );
  paste(field, text.join("\n"));
  await userEvent.fill(fieldOf(host, words.points), "5");
  await userEvent.fill(fieldOf(host, COMMON.content.topic), "Sejarah");
  press(buttonOf(host, words.save(30)));
  await expect
    .poll(() => host.querySelector("h1")?.textContent)
    .toBe(words.done(30));
  expect(stored.size).toBe(30);
  for (const question of stored.values()) {
    expect(question).toMatchObject({ points: 5 });
    expect(question).not.toHaveProperty("wrong_costs");
  }
  expect(filed).toEqual(Array(30).fill({ topic: "Sejarah" }));
});

test("one question keeps the points entered for it, and none is saved while the points of one are missing", async () => {
  const { stored, count } = bank();
  const { host, field } = open();
  paste(field, `${THREE}\nAnswer: A`);
  await expect.poll(() => host.textContent).toContain(words.found(3));
  const second = fieldOf(host, words.pointsOf("Which is this?"));
  expect(second.value).toBe("1");
  await userEvent.clear(second);
  await userEvent.fill(fieldOf(host, words.points), "2");
  press(buttonOf(host, words.save(3)));
  await drawn();
  expect(document.activeElement).toBe(second);
  expect(host.textContent).toContain(ENGLISH.rules.points);
  expect(count()).toBe(0);
  await userEvent.fill(second, "2,5");
  press(buttonOf(host, words.save(3)));
  await expect.poll(() => host.textContent).toContain(words.done(3));
  expect([...stored.values()]).toMatchObject([
    { points: 2 },
    { points: 2.5 },
    { points: 2 },
  ]);
});

/** platform/staff-interface#Section in which a wrong answer costs a point */
test("the page opened with points and a cost of a wrong answer shows both, and keeps its text apart", async () => {
  const { stored } = bank();
  const { host: plain, field: ofPlain } = open();
  expect(plain.textContent).not.toContain(ENGLISH.wrongCosts);
  paste(ofPlain, THREE);
  await expect.poll(() => plain.textContent).toContain(words.found(3));

  window.history.replaceState(null, "", "?points=4&wrong_costs=1");
  onTestFinished(() => {
    window.history.replaceState(null, "", window.location.pathname);
  });
  const { field } = open();
  expect(field.value).toBe("");
  paste(field, THREE.split("\n").slice(0, 4).join("\n"));
  const { host } = open();
  await expect.poll(() => host.textContent).toContain(words.found(1));
  expect(fieldOf(host, words.points).value).toBe("4");
  const cost = fieldOf(host, ENGLISH.wrongCosts);
  expect(cost.value).toBe("1");
  await userEvent.fill(cost, "one");
  press(buttonOf(host, words.save(1)));
  await drawn();
  expect(document.activeElement).toBe(cost);
  await userEvent.fill(cost, "1");
  press(buttonOf(host, words.save(1)));
  await expect.poll(() => host.textContent).toContain(words.done(1));
  expect([...stored.values()]).toMatchObject([{ points: 4, wrong_costs: 1 }]);
});

/** platform/staff-interface#Seven questions about a passage */
test("questions pasted from the page of a passage are each saved as one about it, and the page names it and leads back to it", async () => {
  const { stored } = bank();
  paste(open().field, THREE);
  window.history.replaceState(null, "", "?passage=stm_1");
  onTestFinished(() => {
    window.history.replaceState(null, "", window.location.pathname);
  });
  const { host } = showScreen(pageIn("en"));
  await expect.poll(() => host.querySelector("textarea")).not.toBeNull();
  expect(host.querySelector(".staff-lead")?.textContent).toContain(
    words.about("The rivers of Mars"),
  );
  const field = host.querySelector("textarea");
  if (field === null) {
    throw new Error("the page has no field for the questions");
  }
  expect(field.value).toBe("");
  const seven = Array.from({ length: 7 }, (_, index) =>
    [`${String(index + 1)}. River ${String(index)}?`, "A. Yes", "B. No"].join(
      "\n",
    ),
  );
  paste(field, `${seven.join("\nAnswer: A\n")}\nAnswer: A`);
  await expect.poll(() => host.textContent).toContain(words.found(7));
  press(buttonOf(host, words.save(7)));
  await expect
    .poll(() => host.querySelector("h1")?.textContent)
    .toBe(words.done(7));
  expect([...stored.values()]).toEqual(
    Array(7).fill(expect.objectContaining({ passage: "stm_1" })),
  );
  expect(
    [...host.querySelectorAll("a")]
      .filter((link) => link.getAttribute("href") === "/item-bank/stm_1")
      .map(({ textContent }) => textContent),
  ).toEqual(["The rivers of Mars", words.toPassage]);
});

/** A question of five options, whose last line is `answer`. */
const ofFive = (answer: string) =>
  [
    "1. How do you begin?",
    "A. I ask",
    "B. I read",
    "C. I wait",
    "D. I go",
    "E. I stay",
    answer,
  ].join("\n");

/** platform/staff-interface#Five options from five points to one */
test("a question whose options each give points is saved with those, the most of them for its right option", async () => {
  const { stored } = bank();
  window.history.replaceState(null, "", "?points=4&wrong_costs=1");
  onTestFinished(() => {
    window.history.replaceState(null, "", window.location.pathname);
  });
  const { host, field } = open();
  paste(field, ofFive("Jawaban: A5 B4 C3 D2 E1"));
  await expect
    .poll(() => rowsOf(host))
    .toEqual([
      ["How do you begin?", "5 options \u00b7 Points: A 5, B 4, C 3, D 2, E 1"],
    ]);
  expect(host.querySelector(".provatia-row input")).toBeNull();
  press(buttonOf(host, words.save(1)));
  await expect.poll(() => host.textContent).toContain(words.done(1));
  const [question] = stored.values();
  expect(question).toMatchObject({
    kind: "one_answer",
    right: "A",
    options: [5, 4, 3, 2, 1].map((points) => ({ points })),
  });
  expect(question).not.toHaveProperty("points");
  expect(question).not.toHaveProperty("wrong_costs");
});

/** platform/staff-interface#Letter left out */
test("an option left out of the points is named, and the question is saved once they are entered", async () => {
  const { stored, count } = bank();
  const { host, field } = open("id");
  const { paste: inIndonesian, rules } = INDONESIAN;
  paste(field, ofFive("Jawaban: A5 B4 C3 E1"));
  await expect
    .poll(() => rowsOf(host)[0]?.[1])
    .toContain("Belum ada poin untuk D");
  press(buttonOf(host, inIndonesian.save(1)));
  await drawn();
  const left = fieldOf(host, inIndonesian.pointsOf("D. I go"));
  expect(document.activeElement).toBe(left);
  expect(host.textContent).toContain(rules.points);
  expect(count()).toBe(0);
  await userEvent.fill(left, "7");
  expect(rowsOf(host)[0]?.[1]).not.toContain(inIndonesian.lacksPoints("D"));
  press(buttonOf(host, inIndonesian.save(1)));
  await expect.poll(() => host.textContent).toContain(inIndonesian.done(1));
  expect([...stored.values()]).toMatchObject([
    { right: "D", options: [5, 4, 3, 7, 1].map((points) => ({ points })) },
  ]);
});

test("the first 200 questions of a paste are read, and the page says that the rest is pasted later", async () => {
  bank();
  const { host, field } = open();
  const many = (count: number) =>
    Array.from({ length: count }, (_, index) =>
      [
        `${String(index + 1)}. Is this planet ${String(index)}?`,
        "A. Mars",
        "B. Venus",
        "Answer: A",
      ].join("\n"),
    ).join("\n");
  paste(field, many(200));
  await expect.poll(() => host.textContent).toContain(words.found(200));
  expect(host.textContent).not.toContain(words.tooMany(200));
  field.select();
  paste(field, many(201));
  await expect.poll(() => host.textContent).toContain(words.tooMany(200));
  expect(rowsOf(host)).toHaveLength(200);
});

test("a pasted question with two options that read the same says so before it is saved", async () => {
  answerRequests(() => ({ data: [] }));
  const { host, field } = open();
  paste(field, "1. Which is red?\nA. Mars\nB. Venus\nC. Mars\nAnswer: A");
  await expect
    .poll(() => rowsOf(host)[0]?.[1])
    .toContain(words.readsAs("C", "A"));
});
