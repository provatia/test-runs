/** The page of pasted questions. */
import { useState } from "react";
import { expect, onTestFinished, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ENGLISH as COMMON } from "../../../../../../src/locales/english.ts";
import { INDONESIAN as COMMON_IN_INDONESIAN } from "../../../../../../src/locales/indonesian.ts";
import { ENGLISH as ITEM_BANK } from "../../../../../../src/locales/item-bank/english.ts";
import { LocaleContext } from "../../../../../../src/locales/localization.tsx";
import {
  itemBankStrings,
  newTestStrings,
  questionStrings,
  textEditorStrings,
} from "../../../../../../src/locales/part-strings.ts";
import { ENGLISH } from "../../../../../../src/locales/question/english.ts";
import { INDONESIAN } from "../../../../../../src/locales/question/indonesian.ts";
import { ENGLISH as TEXT_EDITOR } from "../../../../../../src/locales/text-editor/english.ts";
import { usePath } from "../../../../../../src/navigation/routing.tsx";
import { PasteQuestions } from "../../../../../../src/screens/item-bank/question/paste/paste-questions.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  keptDrafts,
  press,
  shownButton,
  showScreen,
} from "../../../../../support.tsx";
import { CIVIL_SERVICE } from "../../../../../test-templates.ts";
import { held, RED } from "./told.ts";

await questionStrings.load("en");
await questionStrings.load("id");
await textEditorStrings.load("en");
await textEditorStrings.load("id");
await itemBankStrings.load("id");
await newTestStrings.load("id");

const { paste: words } = ENGLISH;
const { answers } = ITEM_BANK;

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

/** Pastes `text`, copied beside `html` and `files`, into `field`. */
function paste(
  field: HTMLTextAreaElement,
  text: string,
  html = "",
  ...files: readonly File[]
): void {
  field.focus();
  const clipboardData = new DataTransfer();
  clipboardData.setData("text/plain", text);
  clipboardData.setData("text/html", html);
  files.forEach((file) => clipboardData.items.add(file));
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

/** The questions found, by their names in `host`, each with what is said of it. */
function rowsOf(host: HTMLElement): readonly (readonly string[])[] {
  return [...host.querySelectorAll("section summary")].map((summary) => [
    summary.firstChild?.textContent ?? "",
    summary.lastChild?.textContent ?? "",
  ]);
}

/** The row in `host` of the question that is named `name`. */
function rowOf(host: HTMLElement, name: string): HTMLDetailsElement {
  const row = [...host.querySelectorAll("details")].find(
    (each) => each.querySelector("summary")?.firstChild?.textContent === name,
  );
  if (row === undefined) {
    throw new Error(`the page has no row "${name}"`);
  }
  return row;
}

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

/**
 * Answers each question sent with the item it is stored as, once each key,
 * and each picture with its place, and keeps what each item is filed under.
 */
function bank(
  fails: (count: number) => boolean | Promise<boolean> = () => false,
  refuses: (picture: number) => boolean = () => false,
) {
  const stored = new Map<string, unknown>();
  const filed: unknown[] = [];
  const pictures: string[] = [];
  const changes: (readonly [string, unknown])[] = [];
  let count = 0;
  answerRequests(async (path, body, headers) => {
    if (path.startsWith("/v1/question-files")) {
      pictures.push(path);
      const { length } = pictures;
      return refuses(length)
        ? Response.json(
            {
              status: 422,
              code: "invalid_request",
              detail: "the picture is too large",
              errors: [{ field: "/file", detail: "is too large" }],
            },
            {
              status: 422,
              headers: { "Content-Type": "application/problem+json" },
            },
          )
        : Response.json(
            {
              root:
                new URLSearchParams(path.split("?")[1]).get("root") ?? "root_1",
              path: `file-${String(length)}.png`,
            },
            { status: 201 },
          );
    }
    if (path === "/v1/topics") {
      return { data: [] };
    }
    if (path === `/v1/test-templates/${CIVIL_SERVICE.id}`) {
      return CIVIL_SERVICE;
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
    count += 1;
    if (await fails(count)) {
      throw new TypeError("the network is gone");
    }
    const [, item] = /^\/v1\/questions\/(itm_\d+)\/versions$/.exec(path) ?? [];
    if (item !== undefined) {
      const changed = JSON.parse(body ?? "") as { readonly version: number };
      changes.push([item, changed]);
      return Response.json(
        { id: item, version: changed.version + 1, question: {} },
        { status: 201 },
      );
    }
    expect(path).toBe("/v1/questions");
    stored.set(headers.get("idempotency-key") ?? "", JSON.parse(body ?? ""));
    return Response.json(
      { id: `itm_${String(stored.size)}`, version: 1, question: {} },
      { status: 201 },
    );
  });
  return { stored, filed, pictures, changes, count: () => count };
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

/**
 * platform/staff-interface/questions#Three questions, one without an answer
 * platform/staff-interface/questions#Question paper of a class test
 */
test("three questions are shown as they were read, and saved once the right option of the one without an answer is chosen", async () => {
  const { stored, count } = bank();
  const { host, field } = open();
  expect(host.textContent).toContain(words.purpose);
  paste(field, THREE);
  await expect
    .poll(() => rowsOf(host))
    .toEqual([
      [words.numbered(1), words.areRight("B", 1)],
      [words.numbered(2), words.areRight("B", 1)],
      [words.numbered(3), words.noAnswer],
    ]);

  expect(host.querySelector("[role=status]")?.textContent).toBe(words.found(3));

  press(buttonOf(host, words.save(3)));
  await drawn();
  const choice = host.querySelector<HTMLElement>("select[aria-invalid]");
  expect(document.activeElement).toBe(choice);
  expect(host.textContent).toContain(words.chooseRule);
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
  expect(
    host.querySelector('a[href="/item-bank/assembly?item=itm_1,itm_2,itm_3"]')
      ?.textContent,
  ).toBe(ITEM_BANK.itemBank.putInNewTest(3));
  // The page forgets the draft once it has shown what was saved.
  await expect.poll(keptDrafts).toEqual([]);
});

/**
 * platform/staff-interface/questions#Question opened before it is saved
 * platform/staff-interface/questions#Explanation that names a letter
 */
test("a question is shown as candidates will see it once its row is opened, with its letters and its right option chosen", async () => {
  const { stored } = bank();
  const { host, field } = open();
  paste(
    field,
    [
      ...["7. Which is red?", "A. Venus", "B. Mars", "Answer: B"],
      ...["8. Look up.", "Which is nearer?", "a) Mars", "b) Venus"],
      ...["Answer: b", "Explanation: Not a, by far."],
    ].join("\n"),
  );
  await expect
    .poll(() => rowsOf(host))
    .toEqual([
      [words.numbered(7), words.areRight("B", 1)],
      [words.numbered(8), words.areRight("B", 1) + words.withExplanation],
    ]);
  const [first, second] = [7, 8].map((number) =>
    rowOf(host, words.numbered(number)),
  );
  expect([first?.open, second?.open]).toEqual([true, false]);
  expect(host.querySelectorAll("provatia-item")).toHaveLength(1);
  await userEvent.click(second?.querySelector("summary") ?? host);
  const shown = page.elementLocator(second ?? host);
  await expect.element(shown.getByText("Which is nearer?")).toBeVisible();
  const choices = shown.getByRole("radio");
  await expect
    .poll(() =>
      choices.elements().map((each) => (each as HTMLInputElement).checked),
    )
    .toEqual([false, true]);
  await expect
    .element(shown.getByRole("radio", { name: "b. Venus" }))
    .toBeChecked();
  await expect.element(shown.getByText("Not a, by far.")).toBeVisible();
  press(buttonOf(host, words.save(2)));
  await expect.poll(() => host.textContent).toContain(words.done(2));
  expect([...stored.values()]).toMatchObject([
    { look: { labels: "capital_letters" } },
    { look: { labels: "small_letters" } },
  ]);
});

test("a question of signs alone is saved under them", async () => {
  const { stored } = bank();
  const { host, field } = open();
  paste(
    field,
    "1. \u25cb \u25a1 \u25cb \u2026\nA. \u25cb\nB. \u25a1\nAnswer: B",
  );
  await expect.poll(() => rowsOf(host)).toHaveLength(1);
  press(buttonOf(host, words.save(1)));
  await expect.poll(() => host.textContent).toContain(words.done(1));
  expect([...stored.values()]).toMatchObject([
    { title: "\u25cb \u25a1 \u25cb \u2026" },
  ]);
});

test("a question chosen for a section gives what its best option does, written with a comma", async () => {
  bank();
  window.history.replaceState(
    null,
    "",
    `?template=${CIVIL_SERVICE.id}&section=TKP`,
  );
  onTestFinished(() => {
    window.history.replaceState(null, "", window.location.pathname);
  });
  const { host } = showScreen(pageIn("en"));
  await expect.poll(() => host.querySelector("textarea")).not.toBeNull();
  const [field] = host.querySelectorAll("textarea");
  if (field !== undefined) {
    paste(field, "1. Which is red?\nA. Venus\nB. Mars\nAnswer: A1 B2,5");
  }
  await expect.poll(() => rowsOf(host)).toHaveLength(1);
  press(buttonOf(host, words.save(1)));
  await expect.poll(() => host.textContent).toContain(words.done(1));
  const kept = keptDrafts().map((name) => localStorage.getItem(name) ?? "");
  expect(kept.find((draft) => draft.includes("TKP"))).toContain('"points":2.5');
});

/** platform/staff-interface/questions#Question that stands twice */
test("a question that stands twice is said to be saved once", async () => {
  const { stored } = bank();
  const { host, field } = open();
  paste(field, `${THREE}\nAnswer: A\n${THREE.replace("1.", "4.")}\nAnswer: A`);
  await expect.poll(() => rowsOf(host)).toHaveLength(3);
  expect(
    rowsOf(host).every(([, said]) => said?.includes(words.isRepeated)),
  ).toBe(true);
  press(buttonOf(host, words.save(3)));
  await expect.poll(() => host.textContent).toContain(words.done(3));
  expect(stored.size).toBe(3);
});

/** platform/staff-interface/questions#Answer that names two letters */
/** platform/staff-interface/questions#Several right options in a section with a cost */
test("a question whose answer names two letters shows both chosen, says what its section asks for, and is saved with several answers at no cost", async () => {
  window.history.replaceState(null, "", "?points=4&least=-1&most=4");
  onTestFinished(() => {
    window.history.replaceState(null, "", window.location.pathname);
  });
  const { stored } = bank();
  const { host, field } = open();
  paste(field, "Which hold iron?\nA. Mars\nB. Gold\nC. Rust\nAnswer: C, A");
  await expect
    .poll(() => rowsOf(host))
    .toEqual([
      [
        words.numbered(1),
        `${words.areRight("A and C", 2)} \u00b7 ${words.scoresOtherwise(answers.mustGive(-1, 4))}`,
      ],
    ]);
  const choices = page.elementLocator(host).getByRole("checkbox");
  await expect
    .poll(() =>
      choices.elements().map((each) => (each as HTMLInputElement).checked),
    )
    .toEqual([true, false, true]);
  press(buttonOf(host, words.save(1)));
  await expect.poll(() => host.textContent).toContain(words.done(1));
  const [question] = [...stored.values()];
  expect(question).toMatchObject({
    kind: "several_answers",
    right: ["A", "C"],
    points: 4,
  });
  expect(question).not.toHaveProperty("wrong_costs");
});

/** platform/staff-interface/questions#Answer that leaves open which option it names */
test("an answer that names one letter or another is said beside its question, which is saved once one is chosen", async () => {
  const { stored } = bank();
  const { host, field } = open();
  // One without a number is called by its place.
  paste(field, "Which is red?\nA. Venus\nB. Mars\nAnswer: A or B");
  await expect
    .poll(() => rowsOf(host)[0]?.[1])
    .toContain(words.unclearAnswer("A or B"));
  expect(rowsOf(host)[0]?.[0]).toBe(words.numbered(1));
  expect(host.textContent).not.toContain(words.chooseRule);
  await userEvent.selectOptions(
    host.querySelector("section select") ?? host,
    "B",
  );
  expect(host.textContent).not.toContain(words.unclearAnswer("A or B"));
  press(buttonOf(host, words.save(1)));
  await expect.poll(() => host.textContent).toContain(words.done(1));
  expect([...stored.values()]).toMatchObject([{ right: "B" }]);
});

/** platform/staff-interface/questions#Row with a letter forgotten */
test("the options of a row that keep their letters are named where another has none, and one alone is an initial", async () => {
  bank();
  const { host, field } = open();
  paste(
    field,
    [
      "Soal\tA\tB\tC\tD\tKunci",
      "Red?\tA. Venus\tB. Mars\tJupiter\tD. Saturn\tB",
      "Who was it?\tSoekarno\tB. J. Habibie\tMegawati\t\tB",
      "Blue?\tA. Neptune\tB. Mars\t\t\tA",
    ].join("\n"),
  );
  await expect
    .poll(() => rowsOf(host).map(([, note]) => note))
    .toEqual([
      `${words.areRight("B", 1)} \u00b7 ${words.haveLetterTwice("A, B, and D")}`,
      words.areRight("B", 1),
      words.areRight("A", 1),
    ]);
  expect(host.textContent).toContain("B. Mars");
});

/** platform/staff-interface/questions#Explanation of a question without an answer line */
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
  await expect
    .poll(() => rowsOf(host).map(([, said]) => said))
    .toEqual([
      words.noAnswer + words.withExplanation,
      words.optionPoints("A 5, B 1") + words.withExplanation,
    ]);
  const inFirst = page.elementLocator(rowOf(host, words.numbered(1)));
  await expect.element(inFirst.getByText("Its dust is <rust>,")).toBeVisible();
  await expect.element(inFirst.getByText("and much of it.")).toBeVisible();
  await userEvent.selectOptions(
    host.querySelector("section select") ?? host,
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

/** platform/staff-interface/questions#Saving interrupted */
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
    .poll(() => host.querySelector("[role=alert]"), { timeout: 20_000 })
    .not.toBeNull();
  expect(host.textContent).toContain(words.keptOf(40, 100));

  const again = open().host;
  expect(again.textContent).toContain(COMMON.restored);
  press(buttonOf(again, words.saveOthers(60)));
  await expect
    .poll(() => again.querySelector("h1")?.textContent, { timeout: 20_000 })
    .toBe(words.done(100));
  expect(stored.size).toBe(100);
  expect(count()).toBe(101);
});

test("how many questions are saved is read out once the saving stops, and not at each", async () => {
  const third = Promise.withResolvers<boolean>();
  bank((sent) => sent === 3 && third.promise);
  const { host, field } = open();
  paste(field, `${THREE}\nAnswer: A`);
  await expect.poll(() => host.textContent).toContain(words.found(3));
  press(buttonOf(host, words.save(3)));
  await expect.poll(() => host.textContent).toContain(words.keptOf(2, 3));
  // Only what enters a region while it is live is read out.
  const region = host.querySelector("[role=status]:empty");
  third.resolve(true);
  await expect.poll(() => region?.textContent).toBe(words.keptOf(2, 3));
});

/** platform/staff-interface/questions#Key corrected after a part was saved */
test("a question that was changed after it was saved is saved again as its next version", async () => {
  const { stored, changes } = bank((sent) => sent === 3);
  const { host, field } = open();
  paste(field, `${THREE}\nAnswer: A`);
  await expect.poll(() => rowsOf(host)).toHaveLength(3);
  press(buttonOf(host, words.save(3)));
  await expect.poll(() => host.textContent).toContain(words.keptOf(2, 3));
  expect(rowsOf(host)[1]?.[1]).toContain(words.isSaved);

  await userEvent.fill(
    field,
    `${THREE}\nAnswer: A`.replace("Saturn\nAnswer: B", "Saturn\nAnswer: A"),
  );
  await expect.poll(() => host.textContent).toContain(words.keptOf(1, 3));
  expect(rowsOf(host)[1]?.[1]).toBe(words.areRight("A", 1));
  press(buttonOf(host, words.saveOthers(2)));
  await expect.poll(() => host.textContent).toContain(words.done(3));
  expect(stored.size).toBe(3);
  expect(changes).toMatchObject([["itm_2", { right: "A", version: 1 }]]);
});

/** platform/staff-interface/questions#Topic changed after a part was saved */
test("a topic entered or emptied after a part was saved is that of each question, without another version", async () => {
  const { stored, filed, changes } = bank((sent) => sent === 3);
  const { host, field } = open();
  paste(field, `${THREE}\nAnswer: A`);
  await expect.poll(() => rowsOf(host)).toHaveLength(3);
  const topic = fieldOf(host, COMMON.content.topic);
  await userEvent.fill(topic, "Planets");
  press(buttonOf(host, words.save(3)));
  await expect.poll(() => host.textContent).toContain(words.keptOf(2, 3));

  await userEvent.fill(topic, " Planets ");
  expect(host.textContent).toContain(words.keptOf(2, 3));
  await userEvent.fill(topic, "");
  await expect.poll(() => host.textContent).not.toContain(words.keptOf(2, 3));
  press(buttonOf(host, words.save(3)));
  await expect.poll(() => host.textContent).toContain(words.done(3));
  expect(stored.size).toBe(3);
  expect(changes).toEqual([]);
  expect(filed).toEqual([
    ...Array<unknown>(2).fill({ topic: "Planets" }),
    ...Array<unknown>(2).fill({ topic: null }),
  ]);
});

/** The HTML of a picture of one pixel, of which the document says `alt`. */
const pictured = (alt = "") => `<p>${held(RED, alt)}</p>`;

/** The HTML of `text`, a paragraph to a line, with what `behind` has behind some. */
const written = (text: string, behind: Readonly<Record<string, string>>) =>
  text
    .split("\n")
    .map((line) => `<p>${line}</p>${behind[line] ?? ""}`)
    .join("\n");

test("what a paste leaves out stands in the text, and beside its question", async () => {
  const { host, field } = open();
  paste(
    field,
    THREE,
    written(THREE, { "2. Which is this?": `<p><img src="file:///a.png"></p>` }),
  );
  await expect.poll(() => field.value).toContain("Which is this?\n[picture]\n");
  await expect
    .poll(() => rowsOf(host)[1]?.[1])
    .toContain(words.leftOut.picture);
});

/**
 * platform/staff-interface/questions#Picture between a question and its options
 * platform/staff-interface/questions#Picture that nobody described
 */
test("a picture that comes with a question is stored, shown in its place, and saved with it once it is described", async () => {
  const { stored, pictures } = bank();
  const { host, field } = open();
  const text = `${THREE}\nAnswer: A`;
  paste(
    field,
    text,
    written(text, {
      "1. Which planet is red?": pictured("A red dot"),
      "2. Which is this?": pictured(),
    }),
  );
  await expect
    .poll(() => field.value)
    .toContain("1. Which planet is red?\n[picture 1]\nA. Venus");
  expect(field.value).toContain("2. Which is this?\n[picture 2]\nA. Earth");
  await expect
    .poll(() => rowsOf(host))
    .toEqual([
      [words.numbered(1), words.areRight("B", 1)],
      [
        words.numbered(2),
        `${words.areRight("B", 1)} \u00b7 ${words.isUndescribed}`,
      ],
      [words.numbered(3), words.areRight("A", 1)],
    ]);
  await expect
    .poll(() => (buttonOf(host, words.save(3)) as HTMLButtonElement).disabled)
    .toBe(false);
  expect(pictures).toEqual([
    "/v1/question-files",
    "/v1/question-files?root=root_1",
  ]);
  const [first, second] = [1, 2].map((number) =>
    rowOf(host, words.numbered(number)),
  ) as [HTMLDetailsElement, HTMLDetailsElement];
  await expect
    .element(page.elementLocator(first).getByRole("img", { name: "A red dot" }))
    .toHaveAttribute(
      "src",
      expect.stringContaining("/v1/question-files/root_1/file-1.png"),
    );
  expect(second.open).toBe(true);

  press(buttonOf(host, words.save(3)));
  await drawn();
  const description = fieldOf(second, TEXT_EDITOR.describe(1, 1));
  expect(document.activeElement).toBe(description);
  expect(second.textContent).toContain(TEXT_EDITOR.describeRule);
  expect(stored.size).toBe(0);
  await userEvent.type(description, 'A "ringed" planet');
  press(buttonOf(host, words.save(3)));
  await expect.poll(() => host.textContent).toContain(words.done(3));
  expect([...stored.values()]).toMatchObject([
    {
      text: '<p>Which planet is red?</p><p><img src="file-1.png" alt="A red dot"/></p>',
      root: "root_1",
    },
    {
      text: '<p>Which is this?</p><p><img src="file-2.png" alt="A &quot;ringed&quot; planet"/></p>',
      root: "root_1",
    },
    { text: "<p>Which is nearest the Sun?</p>" },
  ]);
  expect([...stored.values()][2]).not.toHaveProperty("root");
});

test("a question of pictures that only decorate is not saved, since nothing names it", async () => {
  const { stored } = bank();
  const { host, field } = open();
  paste(
    field,
    "1. \nA. \nB. \nAnswer: B",
    `<p>1. </p>${pictured()}<p>A. ${pictured()}</p><p>B. ${pictured()}</p><p>Answer: B</p>`,
  );
  await expect.poll(() => rowsOf(host)).toHaveLength(1);
  const row = host.querySelector("section details");
  const decorating = () => [
    ...(row?.querySelectorAll<HTMLInputElement>("input[type=checkbox]") ?? []),
  ];
  await expect.poll(decorating).toHaveLength(3);
  for (const decorates of decorating()) {
    decorates.click();
    await drawn();
  }
  expect(decorating().every(({ checked }) => checked)).toBe(true);
  const save = buttonOf(host, words.save(1)) as HTMLButtonElement;
  // The last of the pictures may still be on its way.
  await expect.poll(() => save.disabled).toBe(false);
  expect(rowsOf(host)[0]?.[1]).toContain(words.isUndescribed);
  press(save);
  await drawn();
  expect(stored.size).toBe(0);
});

test("a document pasted over what was written stands there as it says, and one undoing takes it back", async () => {
  bank();
  const { field } = open();
  await userEvent.fill(field, "1. Old?");
  field.select();
  paste(
    field,
    "1. Is 2 < 3 &amp; 4 > 3?\nA. Yes, it is",
    `<p>1. Is 2 &lt; 3 &amp;amp; 4 &gt; 3?</p>${pictured()}<p>A. Yes,&nbsp; it is</p>`,
  );
  expect(field.value).toBe(
    "1. Is 2 < 3 &amp; 4 > 3?\n[picture 1]\nA. Yes,  it is",
  );
  await userEvent.keyboard("{ControlOrMeta>}z{/ControlOrMeta}");
  expect(field.value).toBe("1. Old?");
});

/** platform/staff-interface/questions#Picture pasted on its own */
test("a picture pasted on its own stands where the cursor is, and one beside the words of a spreadsheet is none", async () => {
  bank();
  const { host, field } = open();
  const picture = new File([RED], "image.png", { type: "image/png" });
  paste(field, "1. Which is this?\nA. Venus\nB. Mars\nAnswer: B", "", picture);
  await expect.poll(() => rowsOf(host)).toHaveLength(1);
  expect(field.value).not.toContain("[picture");
  field.setSelectionRange(17, 17);
  paste(field, "", `<img src="https://pictures.example/a.png">`, picture);
  await expect
    .poll(() => field.value)
    .toBe("1. Which is this?[picture 1]\nA. Venus\nB. Mars\nAnswer: B");
  field.setSelectionRange(field.value.length, field.value.length);
  paste(field, "image.png", "", picture);
  await expect.poll(() => field.value).toMatch(/B\[picture 2\]$/);
  // The browser would leave the page for a file that is dropped.
  const dataTransfer = new DataTransfer();
  dataTransfer.items.add(picture);
  const dropped = { dataTransfer, bubbles: true, cancelable: true };
  expect(field.dispatchEvent(new DragEvent("drop", dropped))).toBe(false);
  await expect.poll(() => field.value).toMatch(/B\[picture 2\]\[picture 3\]$/);
  // None is on its way when the next test begins.
  await expect
    .poll(() => (buttonOf(host, words.save(1)) as HTMLButtonElement).disabled)
    .toBe(false);
});

test("a paste sends each picture and each question once, however many there are", async () => {
  const { pictures, count } = bank();
  const requests = async (questions: number) => {
    const before = pictures.length + count();
    const { host, field } = open();
    const numbers = Array.from({ length: questions }, (_, index) => index + 1);
    const asked = (number: number, picture = "") =>
      `<p>${String(number)}. Which is this?</p>${picture}<p>A. Mars ${String(number)}</p><p>B. Venus</p><p>Answer: A</p>`;
    paste(
      field,
      numbers.map((each) => asked(each).replaceAll(/<\/?p>/g, "\n")).join("\n"),
      numbers.map((each) => asked(each, pictured("A planet"))).join(""),
    );
    const save = () =>
      buttonOf(host, words.save(questions)) as HTMLButtonElement;
    await expect.poll(() => host.textContent).toContain(words.save(questions));
    await expect.poll(() => save().disabled).toBe(false);
    press(save());
    await expect.poll(() => host.textContent).toContain(words.done(questions));
    return pictures.length + count() - before;
  };
  expect(await requests(2)).toBe(4);
  expect(await requests(20)).toBe(40);
});

/** platform/staff-interface/questions#Picture that cannot be read */
test("a picture that the platform refuses is said to be left out, and its question keeps the others", async () => {
  const { stored } = bank(undefined, (picture) => picture === 2);
  const { host, field } = open();
  const text = "1. Which is this?\nA. Venus\nB. Mars\nAnswer: B";
  const pictures = pictured("A dot") + pictured("Another");
  paste(field, text, written(text, { "1. Which is this?": pictures }));
  await expect
    .poll(() => rowsOf(host)[0]?.[1])
    .toContain(words.leftOut.picture);
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toContain(TEXT_EDITOR.fileRule);
  press(buttonOf(host, words.save(1)));
  await expect.poll(() => host.textContent).toContain(words.losses);
  expect([...stored.values()]).toMatchObject([
    { text: '<p>Which is this?</p><p><img src="file-1.png" alt="A dot"/></p>' },
  ]);
});

/** {@link THREE} as a word processor copies it with a picture and a formula. */
const WITH_LOSSES = `<p>1. Which planet is red?</p><p>A. Venus</p><p>B. Mars</p><p>Answer: B</p>
<p>2. Which is this?</p><p><img src="file:///a.png"></p><p>A. Earth</p><p>B. Saturn</p><p>Answer: B</p>
<p>3. Which is nearest the Sun?</p><p>A. Mercury <math><mi></mi></math></p><p>B. Earth</p><p>Answer: A</p>`;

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
    const sent = JSON.stringify([...stored.values()]);
    for (const mark of [ENGLISH, INDONESIAN].flatMap(({ paste: { marks } }) =>
      Object.values(marks),
    )) {
      expect(sent).not.toContain(mark);
    }
  }
});

/**
 * platform/staff-interface/questions#Underlined word of a document
 * platform/staff-interface/questions#Words in a colour
 * platform/staff-interface/questions#Right option in bold
 */
test("a question is saved with its underlined word, without the bold of its right option, and among those that lost something where a word was red", async () => {
  const { stored } = bank();
  const { host, field } = open("id");
  const { paste: words } = INDONESIAN;
  paste(
    field,
    "1. Arti rapid?\nA. cepat\nB. lambat\n2. Arti slow?\nA. cepat\nB. lambat\nJawaban: B",
    `<p>1. Arti <u>rapid</u>?</p><p><b>A. cepat</b></p><p>B. <i>lam</i>bat</p>
<p>2. Arti <span style="color:red">slow</span>?</p><p>A. cepat</p><p>B. lambat</p><p><b>Jawaban: B</b></p>`,
  );
  await expect.poll(() => rowsOf(host).length).toBe(2);
  expect(field.value).toContain("Arti [u]rapid[/u]?\nA. [b]cepat[/b]\n");
  expect(field.value).toContain("Arti [warna]slow[/warna]?");
  expect(rowsOf(host)[0]?.[1]).toBe(words.noAnswer);
  expect(rowsOf(host)[1]?.[1]).toContain(words.leftOut.color);
  const right = [...host.querySelectorAll("select")].find(
    ({ labels }) => labels[0]?.textContent === words.right,
  );
  expect([...(right?.options ?? [])].map(({ text }) => text)).toEqual([
    words.choose,
    "A. cepat",
    "B. lambat",
  ]);
  await userEvent.selectOptions(right ?? field, "A");
  press(buttonOf(host, words.save(2)));
  await expect.poll(() => host.textContent).toContain(words.losses);
  expect([...stored.values()]).toMatchObject([
    {
      text: '<p>Arti <span class="qti-underline">rapid</span>?</p>',
      options: [{ text: "cepat" }, { text: "<em>lam</em>bat" }],
    },
    { text: "<p>Arti slow?</p>" },
  ]);
});

/** platform/staff-interface/questions#Letters that nothing shows the words of */
test("a sentence whose letters mark words that nothing shows is named, and saved with the letters as its options", async () => {
  const { stored } = bank();
  const { host, field } = open("id");
  const { paste: words } = INDONESIAN;
  const sentence = "The boy (A) go to (B) school (C) every day.";
  paste(field, `1. ${sentence}`);
  await expect
    .poll(() => rowsOf(host)[0]?.[1])
    .toBe(`${words.noAnswer} \u00b7 ${words.leftOut.marked}`);
  const right = [...host.querySelectorAll("select")].find(
    ({ labels }) => labels[0]?.textContent === words.right,
  );
  expect([...(right?.options ?? [])].map(({ text }) => text)).toEqual([
    words.choose,
    "A",
    "B",
    "C",
  ]);
  await userEvent.selectOptions(right ?? field, "B");
  press(buttonOf(host, words.save(1)));
  await expect.poll(() => host.textContent).toContain(words.losses);
  expect([...stored.values()]).toMatchObject([
    {
      text: `<p>${sentence}</p>`,
      options: [{ text: "A" }, { text: "B" }, { text: "C" }],
      look: { labels: "none" },
      right: "B",
    },
  ]);
});

test("a mark an author typed is named as left out, and any other word in brackets is kept", async () => {
  const { stored } = bank();
  const { host, field } = open();
  paste(
    field,
    "1. Look at the [Picture] and the [map]. Where is it?\nA. Here [rumus]\nB. There\nAnswer: A",
  );
  await expect.poll(() => rowsOf(host).length).toBe(1);
  expect(rowsOf(host)[0]?.[1]).toContain(
    `${words.leftOut.picture} \u00b7 ${words.leftOut.formula}`,
  );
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

/** platform/staff-interface/questions#A picture that was left out is not forgotten */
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
  expect(keptDrafts()).toEqual([]);
});

test("a question saved without its picture is in the list though the saving after it failed", async () => {
  bank((sent) => sent === 3);
  const { host, field } = open();
  paste(field, `${THREE}\nAnswer: A`, WITH_LOSSES);
  await expect.poll(() => host.textContent).toContain(words.found(3));
  press(buttonOf(host, words.save(3)));
  await expect.poll(() => host.querySelector("[role=alert]")).not.toBeNull();
  expect(host.textContent).toContain(words.keptOf(2, 3));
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
  onTestFinished(() => fetching.mockRestore());
  const { host, field } = open();
  paste(field, THREE.split("\n").slice(0, 8).join("\n"));
  await expect.poll(() => host.textContent).toContain(words.found(2));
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

/** platform/staff-interface/questions#Thirty questions of five points */
test("the points and the topic entered once are those of every question", async () => {
  const { stored, filed } = bank();
  const { host, field } = open();
  const text = Array.from(
    { length: 30 },
    (_, index) =>
      `${String(index + 1)}. Is this year ${String(index)}?\nA. Yes\nB. No\nAnswer: A`,
  );
  paste(field, text.join("\n"));
  await expect.poll(() => host.textContent).toContain(words.found(30));
  await userEvent.fill(fieldOf(host, words.points), "5");
  await userEvent.fill(fieldOf(host, COMMON.content.topic), "Sejarah");
  press(await shownButton(host, words.save(30)));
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
  const row = rowOf(host, words.numbered(2));
  await userEvent.click(row.querySelector("summary") ?? host);
  const second = fieldOf(row, ENGLISH.points);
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

/** platform/staff-interface/questions#Section whose options give points of their own */
/** platform/staff-interface/questions#One right option where each gives points */
test("the page opened from a section whose options give points of their own says from how many to how many, and how, and names a question that has one right option", async () => {
  bank();
  expect(open().host.textContent).not.toContain(words.ownPoints(1, 5));
  window.history.replaceState(null, "", "?points=5&least=1&most=5");
  onTestFinished(() => {
    window.history.replaceState(null, "", window.location.pathname);
  });
  const { host, field } = open();
  expect(host.textContent).toContain(
    `${words.ownPoints(1, 5)} ${words.exampleOfPoints}`,
  );
  const options = "A. Venus\nB. Mars\nAnswer:";
  paste(
    field,
    `1. Which is red?\n${options} B\n2. Which is near?\n${options} A1 B5`,
  );
  await expect
    .poll(() => rowsOf(host).map(([, said]) => said))
    .toEqual([
      `${words.areRight("B", 1)} \u00b7 ${words.scoresOtherwise(answers.mustGive(1, 5))}`,
      words.optionPoints("A 1, B 5"),
    ]);
});

/** platform/staff-interface/questions#Section in which a wrong answer costs a point */
test("the page opened with points and a cost of a wrong answer shows both, and keeps its text apart", async () => {
  const { stored } = bank();
  const { host: plain, field: ofPlain } = open();
  expect(plain.textContent).not.toContain(ENGLISH.wrongCosts);
  paste(ofPlain, THREE);
  await expect.poll(() => plain.textContent).toContain(words.found(3));

  window.history.replaceState(null, "", "?points=4&least=-1&most=4");
  onTestFinished(() => {
    window.history.replaceState(null, "", window.location.pathname);
  });
  const { host: left, field } = open();
  expect(field.value).toBe("");
  paste(field, THREE.split("\n").slice(0, 4).join("\n"));
  await expect.poll(() => left.textContent).toContain(words.found(1));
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

test("the page opened in Indonesian shows the points of its section with a comma", async () => {
  const { documentElement: root } = document;
  const { lang } = root;
  root.lang = "id";
  window.history.replaceState(null, "", "?points=2.5&least=-0.5&most=2.5");
  onTestFinished(() => {
    root.lang = lang;
    window.history.replaceState(null, "", window.location.pathname);
  });
  bank();

  const { host, field } = open();
  paste(field, THREE);

  await expect.poll(() => host.textContent).toContain(words.found(3));
  expect(fieldOf(host, words.points).value).toBe("2,5");
  expect(fieldOf(host, ENGLISH.wrongCosts).value).toBe("0,5");
});

/** platform/staff-interface/questions#Essays with a model answer */
test("an essay is shown with what its markers read, and saved without a right option or a cost of a wrong answer", async () => {
  const { stored } = bank();
  window.history.replaceState(null, "", "?points=4&least=-1&most=4");
  onTestFinished(() => {
    window.history.replaceState(null, "", window.location.pathname);
  });
  const { host, field } = open();
  paste(
    field,
    [
      ...["1. Why is Mars red?", "Answer: Its dust holds iron oxide."],
      ...["Explanation: Iron rusts.", "2. Which is red?"],
      ...["A. Venus", "B. Mars", "Answer: B"],
    ].join("\n"),
  );
  const { essay } = COMMON.content.questionKinds;
  await expect
    .poll(() => rowsOf(host))
    .toEqual([
      [
        words.numbered(1),
        `${essay}${words.withGuide}${words.withExplanation} \u00b7 ${words.scoresOtherwise(answers.mustGive(-1, 4))}`,
      ],
      [words.numbered(2), words.areRight("B", 1)],
    ]);
  const first = page.elementLocator(rowOf(host, words.numbered(1)));
  for (const shown of [
    first.getByText("Why is Mars red?"),
    first.getByRole("heading", { name: COMMON.guideForMarkers }),
    first.getByText("Its dust holds iron oxide."),
    first.getByRole("heading", { name: ENGLISH.explanation }),
    first.getByText("Iron rusts."),
  ]) {
    await expect.element(shown).toBeVisible();
  }
  press(buttonOf(host, words.save(2)));
  await expect
    .poll(() => [...stored.values()])
    .toEqual([
      {
        kind: "essay",
        language: "en",
        text: "<p>Why is Mars red?</p>",
        guide: "<p>Its dust holds iron oxide.</p>",
        explanation: "<p>Iron rusts.</p>",
        points: 4,
      },
      expect.objectContaining({ kind: "one_answer", wrong_costs: 1 }),
    ]);
});

/** platform/staff-interface/questions#Seven questions about a passage */
test("questions pasted from the page of a passage are each saved as one about it, and the page names it and leads back to it", async () => {
  const { stored, pictures } = bank();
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
  const text = `${seven.join("\nAnswer: A\n")}\nAnswer: A`;
  paste(field, text, written(text, { "1. River 0?": pictured("A river") }));
  await expect.poll(() => host.textContent).toContain(words.found(7));
  // A question about a passage lies where that does, and so do its pictures.
  await expect.poll(() => pictures).toEqual(["/v1/question-files?root=root_7"]);
  await expect
    .poll(() => (buttonOf(host, words.save(7)) as HTMLButtonElement).disabled)
    .toBe(false);
  press(buttonOf(host, words.save(7)));
  await expect
    .poll(() => host.querySelector("h1")?.textContent)
    .toBe(words.done(7));
  expect([...stored.values()]).toEqual(
    Array(7).fill(expect.objectContaining({ passage: "stm_1" })),
  );
  expect(JSON.stringify([...stored.values()])).not.toContain("root_7");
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

/** platform/staff-interface/questions#Five options from five points to one */
test("a question whose options each give points is saved with those, the most of them for its right option", async () => {
  const { stored } = bank();
  window.history.replaceState(null, "", "?points=4&least=-1&most=4");
  onTestFinished(() => {
    window.history.replaceState(null, "", window.location.pathname);
  });
  const { host, field } = open();
  paste(field, ofFive("Jawaban: A5 B4 C3 D2 E1"));
  await expect
    .poll(() => rowsOf(host))
    .toEqual([
      [
        words.numbered(1),
        `Points: A 5, B 4, C 3, D 2, E 1 \u00b7 ${words.scoresOtherwise(answers.mustGive(-1, 4))}`,
      ],
    ]);
  expect(host.querySelector("section input")).toBeNull();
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

/** platform/staff-interface/questions#Letter left out */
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
  const left = fieldOf(host, inIndonesian.pointsFor("D"));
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

/** platform/staff-interface/questions#Points of a letter without an option */
test("points of a letter that no option has are shown beside the question", async () => {
  bank();
  const { host, field } = open();
  paste(field, ofFive("Jawaban: A5 B4 C3 D2 E1 F0"));
  await expect
    .poll(() => rowsOf(host))
    .toEqual([
      [
        words.numbered(1),
        `Points: A 5, B 4, C 3, D 2, E 1 \u00b7 ${words.unclearAnswer("A5 B4 C3 D2 E1 F0")}`,
      ],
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

/** platform/staff-interface/questions#Pasted options that read the same */
test("two options that read the same keep the questions from being saved until the text has one changed", async () => {
  const { count } = bank();
  const { host, field } = open();
  const asked = (third: string) =>
    `1. Is it dry?\nA. Yes\nB. No\nAnswer: A\n2. Which is red?\nA. Mars\nB. Venus\nC. ${third}\nAnswer: A`;
  paste(field, asked("Mars"));
  await expect
    .poll(() => rowsOf(host)[1]?.[1])
    .toContain(words.readsAs("C", "A"));
  expect(host.querySelectorAll("section details[open]")).toHaveLength(2);
  press(buttonOf(host, words.save(2)));
  await drawn();
  expect(document.activeElement).toBe(field);
  const fault = words.twinRule(2, "A", "C");
  expect(host.textContent).toContain(fault);
  expect(count()).toBe(0);
  field.select();
  paste(field, asked("Earth"));
  await expect.poll(() => host.textContent).not.toContain(fault);
  press(buttonOf(host, words.save(2)));
  await expect.poll(() => host.textContent).toContain(words.done(2));
});

/** A question of three statements. */
const JUDGED = [
  "7. Judge each statement.",
  "No\tStatement\tTrue\tFalse",
  "1.\tMars has two moons.\t\t",
  "2.\tVenus has a moon.\t\t",
  "3.\tVenus is hot.\t\t",
];

/**
 * platform/staff-interface/questions#Table of a word processor
 * platform/staff-interface/questions#One answer missing
 */
test("a table of statements is shown as candidates will judge it, and saved once the statement without an answer has one", async () => {
  const { stored } = bank();
  const { host, field } = open();
  paste(field, [...JUDGED, "Answer: True, False"].join("\n"));
  await expect
    .poll(() => rowsOf(host))
    .toEqual([[words.numbered(7), words.unansweredStatements("3", 1)]]);
  const columnOf = (statement: string, column: string) =>
    page
      .getByRole("radiogroup", { name: statement, exact: true })
      .getByRole("radio", { name: column });
  await expect.element(columnOf("Mars has two moons.", "True")).toBeChecked();
  await expect.element(columnOf("Venus has a moon.", "False")).toBeChecked();
  expect(page.getByRole("radiogroup").elements()).toHaveLength(3);

  press(buttonOf(host, words.save(1)));
  await drawn();
  const missing = columnOf("3. Venus is hot.", "True");
  await expect.element(missing).toHaveFocus();
  expect(host.textContent).toContain(ENGLISH.rules.statement);
  expect(stored.size).toBe(0);
  await userEvent.click(missing);
  await expect
    .poll(() => rowsOf(host)[0]?.[1])
    .toBe(words.rightOfStatements(3, "True, False, True"));
  press(buttonOf(host, words.save(1)));
  await expect.poll(() => host.textContent).toContain(words.done(1));
  expect([...stored.values()]).toMatchObject([
    {
      kind: "statements",
      text: "<p>Judge each statement.</p>",
      columns: [{ text: "True" }, { text: "False" }],
      statements: [
        { text: "Mars has two moons.", right: ["A"] },
        { text: "Venus has a moon.", right: ["B"] },
        { text: "Venus is hot.", right: ["A"] },
      ],
    },
  ]);
});

/** platform/staff-interface/questions#Letter that two headings begin with */
test("an answer that no statement is clear of is said as it stands, and two statements that read the same by their numbers", async () => {
  bank();
  const { host, field } = open();
  paste(field, [...JUDGED, "Answer: all of them"].join("\n"));
  await expect
    .poll(() => rowsOf(host)[0]?.[1])
    .toBe(words.unclearAnswer("all of them"));
  field.select();
  paste(field, JUDGED.join("\n").replace("is hot", "has a moon"));
  await expect
    .poll(() => rowsOf(host)[0]?.[1])
    .toBe(
      `${words.noAnswer} \u00b7 ${words.readsAs("Statement 3", "Statement 2")}`,
    );
  press(buttonOf(host, words.save(1)));
  await drawn();
  expect(host.textContent).toContain(
    words.twinRule(7, "Statement 2", "Statement 3"),
  );
});

/** platform/staff-interface/questions#Sheet without headings */
test.for(["en", "id"] as const)(
  "a sheet without headings is named once, with headings to copy that it is read by, in %s",
  async (language) => {
    const { paste: said } = language === "en" ? ENGLISH : INDONESIAN;
    bank();
    const { host, field } = open(language);
    const rows = ["1\tWhich is red?", "2\tWhich is near?"].map((asked) =>
      [asked, "Venus", "Mars", "Io", "B", "Rust."].join("\t"),
    );
    paste(field, rows.join("\n"));
    await expect.poll(() => host.textContent).toContain(said.withoutHeadings);
    expect(rowsOf(host)).toEqual([]);
    const shown = host.querySelector("code") ?? host;
    getSelection()?.selectAllChildren(shown);
    const headings = String(getSelection());
    expect(headings).toBe(said.headingsToCopy);
    expect(host.textContent).toContain(said.copyHeadings);
    field.select();
    paste(field, [headings, ...rows].join("\n"));
    await expect
      .poll(() => rowsOf(host).map(([name]) => name))
      .toEqual([said.numbered(1), said.numbered(2)]);
    expect(host.textContent).not.toContain(said.withoutHeadings);
  },
);

/** platform/staff-interface/questions#Words as the answer */
test("a row whose answer is the words of an option is named, with what the answer in a row is", async () => {
  bank();
  const { host, field } = open();
  paste(field, "Soal\tA\tB\tKunci\nRed?\tVenus\tMars\tMars");
  await expect.poll(() => host.textContent).toContain("Red? Venus Mars Mars");
  expect(host.textContent).toContain(words.unreadPurpose);
  expect(rowsOf(host)).toEqual([]);
});

/** What stands above the button that saves the questions of `host`. */
function aboveSaving(host: HTMLElement): string | undefined {
  return host
    .querySelector(".staff-actions")
    ?.previousElementSibling?.textContent.replaceAll("\u00a0", " ");
}

/** platform/staff-interface/questions#Right answers in one sentence */
test("the right answer of each question stands above the button that saves them, as a key has it", async () => {
  bank();
  const { host, field } = open("id");
  const options = ["A. Io", "B. Titan", "C. Mars"];
  const statements = [
    "Statement\tTrue\tFalse",
    "Io is a moon.\t[ ]\t[ ]",
    "Mars is a moon.\t[ ]\t[ ]",
  ];
  const many = Array.from(
    { length: 9 },
    (_, n) => `Moon ${String(n)}\t[ ]\t[ ]`,
  );
  paste(
    field,
    [
      ...["1. Which is hot?", ...options, "Jawaban: B"],
      ...["2. Which is cold?", ...options, "Jawaban: A, C"],
      ...["3. Which is far?", ...options],
      ...["4. Which is near?", ...options, "Jawaban: A atau B"],
      ...["5. Which is big?", ...options, "Jawaban: A5 B2,5 C1"],
      ...["6. Why?", "Jawaban: Karena debu."],
      ...["7. Judge each.", ...statements, "Jawaban: True, False"],
      ...["8. Judge both.", ...statements, "Jawaban: True"],
      ...["9. Judge all.", "Statement\tTrue\tFalse", ...many],
      `Jawaban: ${many.map(() => "True").join(", ")}`,
    ].join("\n"),
  );
  const { paste: said } = INDONESIAN;
  const listed = (third: string) =>
    said.rightAnswers(
      `1 B, 2 A dan C, 3 ${third}, 4 ${said.notClear}, 5 A5 B2,5 C1, 6 esai, 7 (True, False), 8 (True, ${said.notClear}), 9 (9 pernyataan)`,
    );
  await expect.poll(() => aboveSaving(host)).toBe(listed(said.none));
  await userEvent.selectOptions(
    rowOf(host, said.numbered(3)).querySelector("select") ?? host,
    "C",
  );
  await expect.poll(() => aboveSaving(host)).toBe(listed("C"));
});

/** platform/staff-interface/questions#Right answers of parts that each count from 1 */
test("the right answers have the numbers of the text, or their places where not each question has one", async () => {
  bank();
  const { host, field } = open();
  const [first = "", second = "", third = ""] = THREE.split(/\n(?=\d\.)/);
  paste(
    field,
    [first, second, third.replace("3.", "1."), "Answer: A"].join("\n"),
  );
  await expect
    .poll(() => aboveSaving(host))
    .toBe(words.rightAnswers("1 B, 2 B; 1 A"));
  field.select();
  paste(field, `${first}\n\n${second.replace("2. ", "")}`);
  await expect
    .poll(() => aboveSaving(host))
    .toBe(words.rightAnswers("1 B, 2 B"));
});

/** platform/staff-interface/questions#Answers above their questions */
test("answers above their questions are listed as not read, with where an answer stands", async () => {
  bank();
  const { host, field } = open();
  const options = ["A. Io", "B. Mars"];
  paste(
    field,
    [
      ...["Jawaban: B", "1. Which is red?", ...options],
      ...["Jawaban: A", "2. Which is a moon?", ...options],
    ].join("\n"),
  );
  await expect
    .poll(() => aboveSaving(host))
    .toBe(words.rightAnswers(`1 ${words.none}, 2 ${words.none}`));
  const unread = [...host.querySelectorAll("section")].find(
    (section) => section.querySelector("h2")?.textContent === words.unread,
  );
  expect(unread?.textContent).toBe(
    [words.unread, words.unreadPurpose, "Jawaban: B", "Jawaban: A"].join(""),
  );
  expect(words.unreadPurpose).toContain("beneath its question");
});

/** platform/staff-interface/questions#What was not read, told as it was found */
test("a screen reader is told how many questions were found, and how many parts were not read", async () => {
  bank();
  const { host, field } = open();
  paste(field, `Science, year 7\n${THREE}\n4. Which is hot?\nA. Mars`);
  await expect
    .poll(() => host.querySelector("[role=status]")?.textContent)
    .toBe(`${words.found(3)}. ${words.unreadOf(2)}.`);
});

test.for(["en", "id"] as const)(
  "the example of the page is read as the questions that it shows, in %s",
  async (language) => {
    const { paste: said } = language === "en" ? ENGLISH : INDONESIAN;
    const { host, field } = open(language);
    const { before, heads, rows, behind } = said.example;
    const table = [heads, ...rows].map((row) => row.join("\t"));
    const example = host.querySelector(".staff-question-written");
    expect(
      [...(example?.querySelectorAll("tr") ?? [])].map((row) =>
        [...row.children].map((cell) => cell.textContent).join("\t"),
      ),
    ).toEqual(table);
    // On a phone, a cell without words is left out, and its heading with it.
    expect(
      [...(example?.querySelectorAll("td, th") ?? [])].filter(
        (cell) => cell.textContent === "",
      ),
    ).toEqual([]);
    paste(field, [before, ...table, behind].join("\n"));
    const rights = language === "en" ? "True, False" : "Benar, Salah";
    await expect
      .poll(() => rowsOf(host))
      .toEqual([
        [said.numbered(1), said.areRight("B", 1) + said.withExplanation],
        [said.numbered(2), said.rightOfStatements(2, rights)],
      ]);
  },
);
