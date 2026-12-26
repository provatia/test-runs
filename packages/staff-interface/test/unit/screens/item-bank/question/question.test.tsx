/** The screen of a new question, and its preview. */
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ENGLISH as COMMON } from "../../../../../src/locales/english.ts";
import { ENGLISH as ITEM_BANK } from "../../../../../src/locales/item-bank/english.ts";
import { INDONESIAN } from "../../../../../src/locales/question/indonesian.ts";
import { ENGLISH } from "../../../../../src/locales/question/english.ts";
import { ENGLISH as TEXT_EDITOR } from "../../../../../src/locales/text-editor/english.ts";
import { navigate } from "../../../../../src/navigation/routing.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  heldAnswer,
  keptDrafts,
  moveCursor,
  press,
  settle,
} from "../../../../support.tsx";
import {
  chooseFile,
  chooseFurther,
  insertPicture,
  open,
  UNDO,
  write,
} from "./support.tsx";
import { beginFormula, formulaField } from "./text/support.tsx";

/** platform/staff-interface/questions#Question with nothing opened */
test("a new question asks for its text, four options, and the right one, and says what the rest is", async () => {
  const { host, labelled, options } = await open();
  expect(options()).toEqual(["", "", "", ""]);
  expect(labelled(ENGLISH.kind).value).toBe("one_answer");
  expect(labelled(ENGLISH.points).value).toBe("1");
  const settings = [...host.querySelectorAll("summary")].map(
    ({ textContent }) => textContent,
  );
  expect(settings).toEqual([
    `${ENGLISH.explanation}None`,
    `${ENGLISH.wrongAnswers}Cost nothing`,
    `${ENGLISH.look.title}${ENGLISH.look.isUsual}`,
    `${ENGLISH.instructions}None`,
    `${ENGLISH.language}English`,
  ]);
});

test("the words of the format stand on no screen of a question", () => {
  const words = (strings: object): string[] =>
    Object.values(strings).flatMap((each: unknown) =>
      typeof each === "function"
        ? [
            String(
              (each as (...values: string[]) => unknown)(
                "1",
                "1",
                "1",
                "1",
                "1",
              ),
            ),
          ]
        : typeof each === "object" && each !== null
          ? words(each)
          : [String(each)],
    );
  for (const strings of [ENGLISH, INDONESIAN]) {
    for (const text of words(strings)) {
      expect(text).not.toMatch(
        /\b(qti|items?|interactions?|stimul(us|i)|responses?|outcomes?|identifiers?|rubrics?)\b/i,
      );
    }
  }
});

test("where a place stands on a picture is said with the comma of Indonesian", () => {
  expect(INDONESIAN.onPicture.standsAt(1, 12.5, 20, 5, 7.5)).toBe(
    "Tempat 1: 12,5 dari kiri, 20 dari atas, lebar 5, tinggi 7,5.",
  );
});

test("what is missing is counted at the top, which has the focus, and each link leads to its field, which says what to do", async () => {
  const requests = answerRequests(() => ({ data: [] }));
  const { host, labelled, textOf, option } = await open();
  await userEvent.fill(textOf(ENGLISH.text), " ");
  await userEvent.fill(option(1), "Venus");
  await userEvent.click(labelled(ENGLISH.isRight(3)));
  await userEvent.fill(labelled(COMMON.content.topic), "a".repeat(101));
  press(buttonOf(host, ENGLISH.save));
  await drawn();
  expect(document.activeElement?.textContent).toContain(ENGLISH.notSaved(4));
  const links = [...host.querySelectorAll<HTMLElement>("[role=alert] a")];
  expect(links.map(({ textContent }) => textContent)).toEqual([
    ENGLISH.missing.text,
    ENGLISH.missing.marked,
    ENGLISH.missing.options,
    ENGLISH.missing.topic,
  ]);
  const { rules } = ENGLISH;
  for (const [index, field, rule] of [
    [0, textOf(ENGLISH.text), rules.text],
    [1, option(3), rules.marked],
    [2, option(2), rules.options],
    [
      3,
      labelled(COMMON.content.topic),
      ITEM_BANK.itemBank.topicRules["/topic"],
    ],
  ] as const) {
    links[index]?.click();
    expect(document.activeElement).toBe(field);
    const notes = (field.getAttribute("aria-describedby") ?? "").split(" ");
    expect(
      notes.map((id) => document.getElementById(id)?.textContent),
    ).toContain(rule);
  }
  expect(requests()).toEqual(["/v1/topics"]);
});

test("a question without a right option is not previewed, and says so", async () => {
  const shown = await open();
  const { host, labelled, textOf, option } = shown;
  await userEvent.fill(textOf(ENGLISH.text), "Which planet is red?");
  await userEvent.fill(option(1), "Venus");
  await userEvent.fill(option(2), "Mars");
  press(buttonOf(host, ENGLISH.preview));
  await drawn();
  expect(document.activeElement?.textContent).toContain(ENGLISH.notShown(1));
  host.querySelector<HTMLElement>("[role=alert] a")?.click();
  expect(document.activeElement).toBe(labelled(ENGLISH.isRight(1)));
  const refused = [...host.querySelectorAll("[aria-invalid]")];
  expect(refused.map(({ role }) => role)).toEqual(["radiogroup"]);
});

test("a question is saved as it was typed, without the options left empty, and is no draft any more", async () => {
  let sent: unknown;
  answerRequests((path, body) => {
    if (path === "/v1/questions") {
      sent = JSON.parse(body ?? "");
      return Response.json(
        { id: "itm_1", version: 1, question: sent },
        { status: 201 },
      );
    }
    return { data: [] };
  });
  const shown = await open();
  const { host, textOf, option } = shown;
  await write(shown);
  await userEvent.click(textOf(ENGLISH.text));
  await userEvent.keyboard(
    "{ControlOrMeta>}a{/ControlOrMeta}If 1 < 2 & 2 < 3,{Enter}",
  );
  await userEvent.keyboard("what <b>follows</b>?");
  await userEvent.fill(option(4), "1 < 3");
  press(buttonOf(host, ENGLISH.save));
  await expect.poll(() => window.location.pathname).toBe("/item-bank/itm_1");
  expect(sent).toEqual({
    kind: "one_answer",
    language: "en",
    text: "<p>If 1 &lt; 2 &amp; 2 &lt; 3,</p><p>what &lt;b&gt;follows&lt;/b&gt;?</p>",
    options: [
      { id: "A", text: "Venus" },
      { id: "B", text: "Mars" },
      { id: "D", text: "1 &lt; 3" },
    ],
    right: "B",
    points: 1,
  });
  expect(keptDrafts()).toEqual([]);
});

test.for([true, false])(
  "a question is filed under its topic as it is saved, and is saved once where that is refused: %s",
  async (isFiled) => {
    let filed: unknown;
    const requests = answerRequests((path, body) => {
      if (path === "/v1/questions") {
        return Response.json({ id: "itm_1", version: 1 }, { status: 201 });
      }
      if (path === "/v1/content/itm_1" && body !== undefined) {
        filed = JSON.parse(body);
        return isFiled
          ? {}
          : Response.json(
              { status: 503, code: "kernel_unavailable", detail: "gone" },
              {
                status: 503,
                headers: { "Content-Type": "application/problem+json" },
              },
            );
      }
      return path === "/v1/topics" ? { data: [{ topic: "Planets" }] } : {};
    });
    const shown = await open();
    const { host, labelled } = shown;
    await write(shown);
    const topic = labelled(COMMON.content.topic);
    await expect
      .poll(() => [...(topic.list?.options ?? [])].map(({ value }) => value))
      .toEqual(["Planets"]);
    await userEvent.fill(topic, "Planets ");
    press(buttonOf(host, ENGLISH.save));
    await expect.poll(() => window.location.pathname).toBe("/item-bank/itm_1");
    expect(filed).toEqual({ topic: "Planets" });
    await expect
      .poll(() => host.textContent)
      .toContain(isFiled ? ENGLISH.saved : ENGLISH.savedWithoutTopic);
    expect(requests().filter((path) => path === "/v1/questions")).toHaveLength(
      1,
    );
    expect(keptDrafts()).toEqual([]);
  },
);

test("a question that is refused stays as it was typed", async () => {
  answerRequests(() =>
    Response.json(
      { status: 503, code: "kernel_unavailable", detail: "gone" },
      {
        status: 503,
        headers: { "Content-Type": "application/problem+json" },
      },
    ),
  );
  const shown = await open();
  await write(shown);
  press(buttonOf(shown.host, ENGLISH.save));
  await expect
    .poll(() => shown.host.querySelector("[role=alert]")?.textContent)
    .toBe(COMMON.problems.kernel_unavailable);
  expect(shown.options()).toEqual(["Venus", "Mars", "", ""]);
});

/** platform/staff-interface/actions#Question half written */
/** platform/staff-interface/questions#Question saved within a formula */
test.for(["question", "passage"])(
  "a %s that is saved while a formula is written in its text holds the formula",
  async (kind) => {
    let sent: { readonly text?: string } | undefined;
    const saved = heldAnswer();
    answerRequests((path, body) => {
      if (path === `/v1/${kind}s`) {
        sent = JSON.parse(body ?? "") as { text: string };
        return saved.answer;
      }
      return { data: [] };
    });
    const shown = await open(`/item-bank/${kind}s/new`);
    const { host, labelled, textOf } = shown;
    const isQuestion = kind === "question";
    if (isQuestion) {
      await write(shown);
    } else {
      await userEvent.fill(labelled(ENGLISH.passage.title), "Fractions");
    }
    await userEvent.fill(
      textOf(isQuestion ? ENGLISH.text : ENGLISH.passage.one),
      "Half is ",
    );
    const text = document.activeElement?.closest<HTMLElement>(".staff-text");
    await beginFormula(text ?? host);
    await userEvent.keyboard("x+1");
    await userEvent.click(
      buttonOf(host, isQuestion ? ENGLISH.save : ENGLISH.passage.save),
    );
    await expect
      .poll(() => sent?.text)
      .toMatch(
        /^<p>Half is ?<math .*<mi>x<\/mi><mo>\+<\/mo><mn>1<\/mn>.*<\/math><\/p>$/,
      );
  },
);

/** platform/staff-interface/questions#Formula with a part that is not known */
test("a question with a formula that cannot be read is neither saved nor previewed, and leads to the formula, open or not", async () => {
  const sent: string[] = [];
  answerRequests((path) => {
    sent.push(path);
    return { data: [] };
  });
  const shown = await open();
  const { host } = shown;
  await write(shown);
  await beginFormula(host);
  await userEvent.keyboard(String.raw`\unknown`);
  for (const press of [ENGLISH.save, ENGLISH.preview]) {
    await userEvent.click(buttonOf(host, press));
    await userEvent.click(
      page.getByRole("link", { name: ENGLISH.missing.formula, exact: true }),
    );
    await expect
      .poll(() => document.activeElement)
      .toBe(host.querySelector("math-field"));
  }

  shown.close();
  // Another page of the browser, which holds nothing but what was stored.
  const again = await open();
  await userEvent.click(buttonOf(again.host, ENGLISH.save));
  await userEvent.click(
    page.getByRole("link", { name: ENGLISH.missing.formula, exact: true }),
  );
  const text = again.textOf(ENGLISH.text);
  await expect.poll(() => document.activeElement).toBe(text);
  expect(text.ariaInvalid).toBe("true");
  expect(sent).not.toContain("/v1/questions");
  expect(window.location.pathname).toBe("/item-bank/questions/new");
});

/** platform/staff-interface/questions#Browser closed within a formula */
test("a formula half written is there after the browser was killed, and opens as it was written", async () => {
  const first = await open();
  await userEvent.click(first.textOf(ENGLISH.text));
  await beginFormula(first.host);
  await userEvent.keyboard("1/2");
  await drawn();
  // Another page of the browser, which holds nothing but what was stored.
  const second = await open();
  const text = second.textOf(ENGLISH.text);
  await userEvent.click(text.querySelector("mn") ?? text);
  await expect
    .poll(
      () => second.host.querySelector<HTMLInputElement>("math-field")?.value,
    )
    .toBe(String.raw`\frac12`);
});

/** platform/staff-interface/questions#Picture stored within a formula */
test("a picture that is stored while a formula of an option is changed stands behind it, and leaves its author to write", async () => {
  const picture = heldAnswer();
  answerRequests((path) =>
    path === "/v1/question-files" ? picture.answer : { data: [] },
  );
  const { host, option, more } = await open();
  const text = option(1);
  text.focus();
  await more(1, TEXT_EDITOR.formula);
  await formulaField(host);
  await userEvent.keyboard("x{Enter}");
  chooseFile(text.closest("[id^=question-option]"), "mars.png");
  await userEvent.click(text.querySelector("mi") ?? text);
  await formulaField(host);
  await userEvent.keyboard("{End}+");
  await picture.give({ root: "root_1", path: "file-1.png" }, { status: 201 });
  const pieces = () =>
    [...text.querySelectorAll("math, img:not(.ProseMirror-separator)")].map(
      ({ localName }) => localName,
    );
  await expect.poll(pieces).toEqual(["math", "img"]);
  await userEvent.keyboard("1{Enter}");
  await expect.poll(() => text.querySelector("mn")).not.toBeNull();
  expect(pieces()).toEqual(["math", "img"]);
});

test("a question half written is there after the browser was killed, with a way to begin anew", async () => {
  const first = await open();
  await write(first);
  await userEvent.fill(first.option(3), "Jup");
  await drawn();
  // Another page of the browser, which holds nothing but what was stored.
  const second = await open();
  expect(second.textOf(ENGLISH.text).textContent).toBe("Which planet is red?");
  expect(second.options()).toEqual(["Venus", "Mars", "Jup", ""]);
  expect(second.labelled(ENGLISH.isRight(2)).checked).toBe(true);
  press(buttonOf(second.host, COMMON.startOver));
  await drawn();
  expect(second.options()).toEqual(["", "", "", ""]);
});

test.for(["the link back", "the browser's button"])(
  "a preview is of the question as it stands, and %s returns to it unchanged, at the button that opened it",
  async (way) => {
    let previewed: unknown;
    answerRequests((path, body) => {
      if (path === "/v1/previews") {
        previewed = JSON.parse(body ?? "");
      }
      return Response.json(
        { status: 503, code: "kernel_unavailable", detail: "gone" },
        {
          status: 503,
          headers: { "Content-Type": "application/problem+json" },
        },
      );
    });
    const shown = await open();
    const { host, options, labelled, textOf } = shown;
    await write(shown);
    press(buttonOf(host, ENGLISH.preview));
    await expect
      .poll(() => host.textContent)
      .toContain(COMMON.problems.kernel_unavailable);
    expect(host.querySelector("h1")?.textContent).toBe(ENGLISH.preview);
    expect(previewed).toMatchObject({
      question: { text: "<p>Which planet is red?</p>", right: "B" },
    });
    if (way === "the link back") {
      host.querySelector<HTMLElement>(".staff-parent a")?.click();
    } else {
      window.history.back();
    }
    await expect
      .poll(() => host.querySelector("h1")?.textContent)
      .toBe(ENGLISH.title);
    await expect
      .poll(() => document.activeElement?.textContent)
      .toBe(ENGLISH.preview);
    expect(document.activeElement?.localName).toBe("button");
    expect(options()).toEqual(["Venus", "Mars", "", ""]);
    expect(textOf(ENGLISH.text).textContent).toBe("Which planet is red?");
    expect(labelled(ENGLISH.isRight(2)).checked).toBe(true);
  },
);

test("an option is moved with the button that keeps the focus, taken out, and added", async () => {
  const shown = await open();
  const { host, options, more, labelled } = shown;
  await write(shown);
  await more(2, ENGLISH.moveUp);
  expect(options()).toEqual(["Mars", "Venus", "", ""]);
  expect(labelled(ENGLISH.isRight(1)).checked).toBe(true);
  expect(document.activeElement).toBe(
    buttonOf(host, ENGLISH.moreAbout(ENGLISH.option(1))),
  );
  expect(
    [...host.querySelectorAll("[role=status]")].map((each) => each.textContent),
  ).toContain(COMMON.order.movedTo("Mars", 1));

  await more(1, ENGLISH.remove);
  expect(options()).toEqual(["Venus", "", ""]);
  expect(host.querySelector("input[type=radio]:checked")).toBeNull();
  expect(document.activeElement).toBe(buttonOf(host, ENGLISH.add));
  press(buttonOf(host, ENGLISH.add));
  await drawn();
  expect(options()).toHaveLength(4);
});

test("the texts of a question in Arabic run from right to left, and the rest of the screen as before", async () => {
  const { host, labelled, textOf, option } = await open();
  const setting = [...host.querySelectorAll("summary")].at(-1);
  setting?.click();
  await userEvent.selectOptions(labelled(ENGLISH.language), "ar");
  await drawn();
  for (const field of [textOf(ENGLISH.text), option(1), option(4)]) {
    expect(getComputedStyle(field).direction).toBe("rtl");
    expect(field.lang).toBe("ar");
  }
  expect(getComputedStyle(buttonOf(host, ENGLISH.save)).direction).toBe("ltr");
  expect(setting?.textContent).toBe(`${ENGLISH.language}Arabic`);
});

test("each language is offered once, under the code that stands for it now", async () => {
  const { labelled } = await open();
  const offered = [
    ...labelled(ENGLISH.language).querySelectorAll("option"),
  ].map(({ value, textContent }) => [value, textContent]);
  const names = offered.map(([, name]) => name);
  expect(new Set(names).size).toBe(names.length);
  for (const language of [
    ["id", "Indonesian"],
    ["he", "Hebrew"],
    ["ja", "Japanese"],
    ["ko", "Korean"],
  ]) {
    expect(offered).toContainEqual(language);
  }
});

/** platform/staff-interface/questions#To an essay and back */
test("a kind that is returned to is as it was left, and the text was kept throughout", async () => {
  const shown = await open();
  const { host, labelled, options, textOf } = shown;
  await write(shown);
  await userEvent.selectOptions(labelled(ENGLISH.kind), "essay");
  expect(textOf(ENGLISH.text).textContent).toBe("Which planet is red?");
  expect(options()).toEqual([]);
  /** platform/staff-interface/questions#Range that a candidate has to be told */
  expect(host.textContent).toContain(ENGLISH.wordsDescription);
  await userEvent.selectOptions(labelled(ENGLISH.kind), "one_answer");
  expect(textOf(ENGLISH.text).textContent).toBe("Which planet is red?");
  expect(options()).toEqual(["Venus", "Mars", "", ""]);
  expect(labelled(ENGLISH.isRight(2)).checked).toBe(true);
});

test("a choice that takes the place of a removed one is right for no statement that the removed one was right for", async () => {
  const { host, labelled, textOf } = await open();
  await userEvent.selectOptions(labelled(ENGLISH.kind), "statements");
  const judged = page.getByRole("radiogroup", { name: ENGLISH.judged(1) });
  const chosen = () =>
    (judged.getByRole("radio").elements() as HTMLInputElement[]).filter(
      ({ checked }) => checked,
    );
  await userEvent.click(judged.getByRole("radio").first());
  expect(chosen()).toHaveLength(1);
  host
    .querySelector("#question-column-A")
    ?.closest("details")
    ?.setAttribute("open", "");
  press(buttonOf(host, ENGLISH.addColumn));
  await drawn();
  press(buttonOf(host, ENGLISH.moreAbout(ENGLISH.column(1))));
  await drawn();
  press(buttonOf(host, ENGLISH.remove));
  await drawn();
  press(buttonOf(host, ENGLISH.addColumn));
  await drawn();
  textOf(ENGLISH.column(3)).focus();
  await userEvent.keyboard("Not stated");
  expect(judged.getByRole("radio").elements()).toHaveLength(2);
  expect(chosen()).toEqual([]);
});

/** platform/staff-interface/accessibility#Right answer that may be thousands */
test("a right number that may be meant as thousands says what it counts as", async () => {
  const { host, labelled } = await open();
  await userEvent.selectOptions(labelled(ENGLISH.kind), "typed");
  const said = () => {
    const ids = labelled(ENGLISH.accepted(1)).getAttribute("aria-describedby");
    return ids === null ? "" : document.getElementById(ids)?.textContent;
  };
  await userEvent.fill(labelled(ENGLISH.accepted(1)), "1.500");
  expect(said()).toBe(ENGLISH.countsAs(1.5, 1500));
  for (const plain of ["1500", "1.5", "0.125", "3.1416"]) {
    await userEvent.fill(labelled(ENGLISH.accepted(1)), plain);
    expect(said()).toBe("");
  }
  await userEvent.click(
    page.getByRole("radio", { name: ENGLISH.typedText, exact: true }),
  );
  await userEvent.fill(labelled(ENGLISH.accepted(1)), "1.500");
  expect(said()).toBe("");
  expect(host.textContent).not.toContain(ENGLISH.countsAs(1.5, 1500));
});

/** platform/staff-interface/questions#Author who needs none of them */
test("the kinds are six and then more, which are shown each with what candidates do, and one chosen keeps the text and takes the focus to its name", async () => {
  const shown = await open();
  const { host, labelled, textOf } = shown;
  await write(shown);
  const kind = labelled(ENGLISH.kind);
  const offered = () =>
    [...kind.querySelectorAll("option")].map(({ textContent }) => textContent);
  const six = Object.values(ITEM_BANK.questionKinds).slice(0, 6);
  expect(offered()).toEqual([...six, ENGLISH.moreKinds]);
  await userEvent.selectOptions(kind, ENGLISH.moreKinds);
  expect(host.textContent).toContain(ENGLISH.kindDescriptions.pairs);
  await chooseFurther(shown, "pairs");
  expect(document.activeElement).toBe(kind);
  expect(offered()).toEqual([
    ...six,
    ITEM_BANK.questionKinds.pairs,
    ENGLISH.moreKinds,
  ]);
  expect(textOf(ENGLISH.text).textContent).toBe("Which planet is red?");
  await expect.poll(() => host.textContent).toContain(ENGLISH.pairsDescription);
  await userEvent.selectOptions(kind, "one_answer");
  expect(shown.options()).toEqual(["Venus", "Mars", "", ""]);
});

/** platform/staff-interface/questions#Gaps in a text */
/** platform/staff-interface/questions#Gap made with the keyboard */
/** platform/staff-interface/questions#Word deleted by mistake */
test("a word is made a gap with the keyboard, its list takes the focus, and all it had is there again when its deletion is undone", async () => {
  const shown = await open();
  const { host, textOf } = shown;
  await write(shown);
  await chooseFurther(shown, "gaps");
  const text = textOf(ENGLISH.markedText);
  expect(text.textContent).toBe("Which planet is red?");
  expect(host.textContent).toContain(ENGLISH.marking.gap);
  await moveCursor(text, "{ArrowDown}{ArrowLeft}");
  await moveCursor(text, "{Shift>}{ArrowLeft}{ArrowLeft}{ArrowLeft}{/Shift}");
  await userEvent.keyboard("{Shift>}{Tab}{/Shift}");
  expect(document.activeElement).toBe(buttonOf(host, ENGLISH.makeGap));
  await userEvent.keyboard("{Enter}");
  const gap = () =>
    host.querySelector<HTMLDetailsElement>("[id^=question-gap-] > *");
  await expect.poll(() => gap()?.open).toBe(true);
  expect(document.activeElement).toBe(gap()?.querySelector("summary"));
  expect(gap()?.querySelector("summary")?.textContent).toBe(
    `1 \u00b7 red${ENGLISH.needsChoice}`,
  );
  const choices = () =>
    [...(gap()?.querySelectorAll("[role=textbox]") ?? [])].map(
      ({ textContent }) => textContent,
    );
  expect(choices()).toEqual(["red", "", ""]);
  textOf(ENGLISH.column(2)).focus();
  await userEvent.keyboard("blue");
  textOf(ENGLISH.column(3)).focus();
  await userEvent.keyboard("green");
  expect(gap()?.querySelector("summary")?.textContent).toContain(
    ENGLISH.choicesOf(3),
  );
  await moveCursor(text, "{ControlOrMeta>}a{/ControlOrMeta}");
  // Changes on end are undone together, for half a second after each.
  settle(600);
  await userEvent.keyboard("{Backspace}");
  await expect.poll(gap).toBeNull();
  await userEvent.keyboard(UNDO);
  await expect.poll(choices).toEqual(["red", "blue", "green"]);
  expect(text.textContent).toBe("Which planet is red?");
  press(buttonOf(host, ENGLISH.unmakeGap));
  await expect.poll(gap).toBeNull();
  expect(text.textContent).toBe("Which planet is red?");
  expect(text.querySelector("[data-gap]")).toBeNull();
});

test("words are marked and unmarked, each with whether it is right", async () => {
  const shown = await open();
  const { host, textOf } = shown;
  await write(shown);
  await chooseFurther(shown, "words");
  // The cursor in a word is enough to choose it.
  await moveCursor(
    textOf(ENGLISH.markedText),
    "{ArrowDown}{ArrowLeft}{ArrowLeft}",
  );
  press(buttonOf(host, ENGLISH.markWords));
  const right = page.getByRole("checkbox", { name: "1 \u00b7 red" });
  await expect.element(right).toHaveFocus();
  await userEvent.keyboard(" ");
  await expect.element(right).toBeChecked();
  expect(
    host.querySelector("[id$=question-text] .staff-text-place")?.textContent,
  ).toBe("red");
  press(buttonOf(host, ENGLISH.unmarkOf("red")));
  await expect.element(right).not.toBeInTheDocument();
  expect(textOf(ENGLISH.markedText).textContent).toBe("Which planet is red?");
});

test("a question in parts asks each part on its own, which is moved, removed, and taken back with all it had", async () => {
  const shown = await open();
  const { host, textOf } = shown;
  await write(shown);
  await chooseFurther(shown, "parts");
  expect(textOf(ENGLISH.textBefore).textContent).toBe("Which planet is red?");
  const headings = () =>
    [...host.querySelectorAll("h2")].map(({ textContent }) => textContent);
  await expect.poll(headings).toEqual([ENGLISH.part(1), ENGLISH.part(2)]);
  const texts = () =>
    [
      ...host.querySelectorAll(
        "[id^=question-part-][id$=-text] [role=textbox]",
      ),
    ].map(({ textContent }) => textContent);
  const field = (part: number) => {
    const found = host.querySelectorAll<HTMLElement>(
      "[id^=question-part-][id$=-text] [role=textbox]",
    )[part - 1];
    if (found === undefined) {
      throw new Error(`there is no part ${String(part)}`);
    }
    return found;
  };
  await userEvent.fill(field(1), "How many moons?");
  await userEvent.fill(field(2), "What colour?");
  press(buttonOf(host, ENGLISH.addPart));
  await expect.poll(headings).toHaveLength(3);
  await userEvent.fill(field(3), "How far?");

  press(buttonOf(host, COMMON.order.moveUp(ENGLISH.part(3))));
  await expect
    .poll(texts)
    .toEqual(["How many moons?", "How far?", "What colour?"]);
  press(buttonOf(host, ENGLISH.removePart(1)));
  await expect.poll(texts).toEqual(["How far?", "What colour?"]);
  expect(document.activeElement).toBe(buttonOf(host, ENGLISH.addPart));
  // One added meanwhile has a name of its own.
  press(buttonOf(host, ENGLISH.addPart));
  await expect.poll(texts).toHaveLength(3);
  press(buttonOf(host, COMMON.undo));
  await expect
    .poll(texts)
    .toEqual(["How many moons?", "How far?", "What colour?", ""]);
  const names = [...host.querySelectorAll("[id^=question-part-][id$=-text]")];
  expect(new Set(names.map(({ id }) => id)).size).toBe(4);

  press(buttonOf(host, ENGLISH.save));
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toContain(ENGLISH.missingIn(4, ENGLISH.missing.text));
});

/** The row of `host` that begins with `name`, which says what it holds. */
function rowOf(host: HTMLElement, name: string): HTMLElement {
  const found = [...host.querySelectorAll("summary")].find((summary) =>
    summary.textContent.startsWith(name),
  );
  if (found === undefined) {
    throw new Error(`there is no row ${name}`);
  }
  return found;
}

test("the row of how many are chosen says the one number that was entered, or both", async () => {
  const { host, labelled } = await open();
  await userEvent.selectOptions(labelled(ENGLISH.kind), "several_answers");
  const row = rowOf(host, ENGLISH.choose);
  const says = () => row.textContent.slice(ENGLISH.choose.length);
  expect(says()).toBe(ENGLISH.anyNumber);
  await userEvent.click(row);
  await userEvent.fill(labelled(ENGLISH.chooseLeast), "2");
  expect(says()).toBe(ENGLISH.chosen("2", ""));
  await userEvent.fill(labelled(ENGLISH.chooseGreatest), "3");
  expect(says()).toBe(ENGLISH.chosen("2", "3"));
  await userEvent.fill(labelled(ENGLISH.chooseLeast), "");
  expect(says()).toBe(ENGLISH.chosen("", "3"));
});

/** platform/questions#Options in two columns with letters */
test("options are given letters and two columns behind one row, which says so, and a size that is no number is asked for again", async () => {
  const shown = await open();
  const { host, labelled } = shown;
  await write(shown);
  const row = (name: string) => rowOf(host, name);
  await userEvent.click(row(ENGLISH.look.title));
  await userEvent.selectOptions(
    labelled(ENGLISH.look.labels),
    ENGLISH.look.labelled.capital_letters,
  );
  await userEvent.selectOptions(labelled(ENGLISH.look.columns), "2");
  expect(row(ENGLISH.look.title).textContent).toBe(
    `${ENGLISH.look.title}A, B, C \u00b7 2 columns`,
  );

  await userEvent.selectOptions(labelled(ENGLISH.kind), "essay");
  expect(row(ENGLISH.look.title).textContent).toBe(
    `${ENGLISH.look.title}${ENGLISH.look.isUsual}`,
  );
  await userEvent.fill(labelled(ENGLISH.look.lines), "many");
  press(buttonOf(host, ENGLISH.save));
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toContain(ENGLISH.missing.look);
  expect(host.textContent).toContain(ENGLISH.rules.look);
});

/** platform/staff-interface/questions#Range that no essay has */
test("a range that no essay has is said of both its fields, to a screen reader as well", async () => {
  const { host, labelled, textOf } = await open();
  await userEvent.fill(textOf(ENGLISH.text), "Why is Mars red?");
  await userEvent.selectOptions(labelled(ENGLISH.kind), "essay");
  await userEvent.fill(labelled(ENGLISH.leastWords), "200");
  await userEvent.fill(labelled(ENGLISH.greatestWords), "100");
  press(buttonOf(host, ENGLISH.save));
  await expect
    .poll(() => host.querySelector("[role=alert] a")?.textContent)
    .toBe(ENGLISH.missing.words);
  const range = page.getByRole("group", { name: ENGLISH.lengthOfEssay });
  await expect
    .element(range)
    .toHaveAccessibleDescription(
      `${ENGLISH.wordsDescription} ${ENGLISH.rules.words}`,
    );
  expect(range.getByRole("textbox").elements()).toEqual([
    labelled(ENGLISH.leastWords),
    labelled(ENGLISH.greatestWords),
  ]);
});

/** A picture as the API stores one, and what else the screen asks for. */
function storePicture() {
  return answerRequests((path) =>
    path.startsWith("/v1/question-files")
      ? path.includes("?") || path === "/v1/question-files"
        ? Response.json({ root: "root_1", path: "file-1.png" }, { status: 201 })
        : new Response(new Blob())
      : { data: [] },
  );
}

/** platform/staff-interface/questions#Picture without a description and no right option */
/** platform/staff-interface/questions#Spaces for a description */
test("a picture without a description, or with spaces for one, and no right option are two links, each to its field, which says what to enter", async () => {
  storePicture();
  const { host, labelled, textOf, option } = await open();
  await userEvent.fill(textOf(ENGLISH.text), "Which planet is this?");
  await userEvent.fill(option(1), "Venus");
  await userEvent.fill(option(2), "Mars");
  await insertPicture(host);
  await expect
    .poll(() =>
      host.querySelector("#question-text img[src]")?.getAttribute("src"),
    )
    .toBe("/v1/question-files/root_1/file-1.png");
  const description = labelled(TEXT_EDITOR.describe(1, 1));
  expect(document.activeElement).toBe(description);
  await userEvent.type(description, "  ");
  press(buttonOf(host, ENGLISH.save));
  await drawn();
  expect(document.activeElement?.textContent).toContain(ENGLISH.notSaved(2));
  const links = [...host.querySelectorAll<HTMLElement>("[role=alert] a")];
  expect(links).toHaveLength(2);
  links[0]?.click();
  expect(document.activeElement).toBe(description);
  expect(host.textContent).toContain(TEXT_EDITOR.describeRule);
  links[1]?.click();
  expect(document.activeElement).toBe(labelled(ENGLISH.isRight(1)));
  expect(host.textContent).toContain(ENGLISH.rules.right);
});

test("a question with a picture names the root of the picture, and what it shows", async () => {
  let sent: unknown;
  answerRequests((path, body) => {
    if (path === "/v1/questions") {
      sent = JSON.parse(body ?? "");
      return Response.json({ id: "itm_1", version: 1 }, { status: 201 });
    }
    return path === "/v1/question-files"
      ? { root: "root_1", path: "file-1.png" }
      : { data: [] };
  });
  const shown = await open();
  await write(shown);
  await insertPicture(shown.host);
  await userEvent.fill(
    shown.labelled(TEXT_EDITOR.describe(1, 1)),
    "A red planet",
  );
  press(buttonOf(shown.host, ENGLISH.save));
  await expect.poll(() => sent).toBeDefined();
  expect(sent).toMatchObject({ root: "root_1" });
  expect((sent as { text: string }).text).toContain(
    '<img src="file-1.png" alt="A red planet"',
  );
  // The page of what was saved follows, and would be that of the next test.
  await expect.poll(() => window.location.pathname).toBe("/item-bank/itm_1");
});

/** The fields of `host` that take an entry. */
function reachable(host: HTMLElement): readonly HTMLElement[] {
  return [
    ...host.querySelectorAll<HTMLElement>("input, select, [role=textbox]"),
  ].filter((field) => field.closest("[inert]") === null);
}

/**
 * platform/staff-interface/actions#Typing while a question is saved
 * platform/staff-interface/actions#Question refused as a whole
 */
test.for(["question", "passage"])(
  "a %s takes nothing while it is saved, and is as it was where that is refused",
  async (what) => {
    const saved = heldAnswer();
    answerRequests((_, body) =>
      body === undefined ? { data: [] } : saved.answer,
    );
    const isQuestion = what === "question";
    const shown = await open(
      `/item-bank/${isQuestion ? "questions" : "passages"}/new`,
    );
    const { host, labelled, textOf } = shown;
    if (isQuestion) {
      await write(shown);
    } else {
      await userEvent.fill(labelled(ENGLISH.passage.title), "Rivers");
      await userEvent.fill(textOf(ENGLISH.passage.one), "Mars is dry.");
    }
    const all = reachable(host).length;
    const save = buttonOf(
      host,
      isQuestion ? ENGLISH.save : ENGLISH.passage.save,
    );
    save.focus();
    press(save);
    await drawn();
    expect(reachable(host)).toEqual([]);
    expect(document.activeElement).toBe(save);
    await saved.give(
      { status: 503, code: "temporarily_unavailable" },
      {
        status: 503,
        headers: { "Content-Type": "application/problem+json" },
      },
    );
    await drawn();
    expect(reachable(host)).toHaveLength(all);
    // Whoever pressed the button at the end of a long form looks there.
    const said = host.querySelector("[role=alert]");
    const [last] = [...host.querySelectorAll("input, select")].slice(-1);
    expect(last && said && last.compareDocumentPosition(said)).toBe(
      Node.DOCUMENT_POSITION_FOLLOWING,
    );
  },
);

/** platform/staff-interface/actions#Returned to while it is saved */
test.for(["question", "passage"])(
  "a %s left and returned to while it is saved takes nothing, is saved once, and is shown",
  async (what) => {
    const saved = heldAnswer();
    const requests = answerRequests((_, body) =>
      body === undefined ? { data: [] } : saved.answer,
    );
    const isQuestion = what === "question";
    const path = `/item-bank/${isQuestion ? "questions" : "passages"}/new`;
    const shown = await open(path);
    const { host, labelled, textOf } = shown;
    if (isQuestion) {
      await write(shown);
    } else {
      await userEvent.fill(labelled(ENGLISH.passage.title), "Rivers");
      await userEvent.fill(textOf(ENGLISH.passage.one), "Mars is dry.");
    }
    const submit = isQuestion ? ENGLISH.save : ENGLISH.passage.save;
    press(buttonOf(host, submit));
    await drawn();

    navigate("/item-bank/elsewhere");
    await expect.poll(() => host.textContent).not.toContain(submit);
    navigate(path);
    await expect.poll(() => host.textContent).toContain(submit);
    expect(reachable(host)).toEqual([]);
    press(buttonOf(host, submit));
    await drawn();
    await saved.give({ id: "itm_1", version: 1 }, { status: 201 });
    await expect.poll(() => window.location.pathname).toBe("/item-bank/itm_1");
    expect(
      requests().filter((each) => /^\/v1\/(questions|passages)$/.test(each)),
    ).toHaveLength(1);
  },
);

/** platform/staff-interface/questions#Two options that read the same */
test("an option that reads the same as one before it says so, and the question is saved once it differs", async () => {
  const requests = answerRequests((_, body) =>
    body === undefined ? { data: [] } : { id: "itm_1", version: 1 },
  );
  const shown = await open();
  await write(shown);
  const said = ENGLISH.readsAs(ENGLISH.option(1));
  await userEvent.fill(shown.option(3), "Saturn");
  expect(shown.host.textContent).not.toContain(said);
  await userEvent.fill(shown.option(3), shown.option(1).textContent);
  await expect
    .poll(() => {
      const notes = shown.option(3).getAttribute("aria-describedby") ?? "";
      return notes
        .split(" ")
        .map((id) => document.getElementById(id)?.textContent)
        .join("");
    })
    .toContain(said);
  press(buttonOf(shown.host, ENGLISH.save));
  await expect.poll(() => shown.host.textContent).toContain(ENGLISH.rules.twin);
  expect(shown.host.textContent).toContain(ENGLISH.missing.twin);
  expect(requests()).not.toContain("/v1/questions");
  await userEvent.fill(shown.option(3), "Saturn");
  press(buttonOf(shown.host, ENGLISH.save));
  await expect.poll(() => window.location.pathname).toBe("/item-bank/itm_1");
  expect(requests()).toContain("/v1/questions");
});

/** platform/staff-interface/actions#Answer to a save lost, and the page opened again */
test.for(["as it was", "changed"])(
  "a question whose saving was not answered is saved once, %s when the page is opened again",
  async (how) => {
    let isLost = true;
    let version = 0;
    const saves: (readonly (string | null | undefined)[])[] = [];
    answerRequests((path, body, headers) => {
      if (body === undefined) {
        return { data: [] };
      }
      saves.push([path, headers.get("idempotency-key"), body]);
      if (isLost) {
        isLost = false;
        return Promise.reject(new TypeError("Failed to fetch"));
      }
      version += 1;
      return Response.json(
        {
          id: "itm_1",
          version,
          root: "root_1",
          path: "question.xml",
          question: JSON.parse(body) as unknown,
        },
        { status: 201 },
      );
    });
    const before = await open();
    await write(before);
    press(buttonOf(before.host, ENGLISH.save));
    await expect
      .poll(() => before.host.querySelector("[role=alert]"))
      .not.toBeNull();

    // Another page of the same browser, as after a reload.
    before.close();
    const again = await open();
    if (how === "changed") {
      await userEvent.fill(again.option(1), "Venus, the morning star");
    }
    press(buttonOf(again.host, ENGLISH.save));
    await expect.poll(() => window.location.pathname).toBe("/item-bank/itm_1");
    const [lost, repeat, change] = saves;
    expect(repeat).toEqual(lost);
    expect(saves).toHaveLength(how === "changed" ? 3 : 2);
    if (how === "changed") {
      const [path, key, body] = change ?? [];
      expect(path).toBe("/v1/questions/itm_1/versions");
      expect(key).not.toBe(lost?.[1]);
      expect(JSON.parse(body ?? "")).toMatchObject({ version: 1 });
    }
    expect(keptDrafts()).toEqual([]);
  },
);

/**
 * platform/staff-interface/actions#Saved before its picture has come
 * platform/staff-interface/actions#Writing goes on while a picture is stored
 */
test.for(["question", "passage"])(
  "a %s is neither saved nor previewed while a picture of it is stored, whose description then takes the focus from nobody who writes",
  async (what) => {
    const stored = heldAnswer();
    const requests = answerRequests((path) =>
      path === "/v1/question-files" ? stored.answer : { data: [] },
    );
    const isQuestion = what === "question";
    const shown = await open(
      `/item-bank/${isQuestion ? "questions" : "passages"}/new`,
    );
    const { host } = shown;
    if (isQuestion) {
      await write(shown);
    }
    chooseFile(host.querySelector("#question-text"), "mars.png");
    await expect.poll(requests).toContain("/v1/question-files");
    await drawn();
    const buttons = isQuestion
      ? [ENGLISH.save, ENGLISH.preview]
      : [ENGLISH.passage.save];
    const areDisabled = () =>
      buttons.map((name) => buttonOf(host, name).hasAttribute("disabled"));
    expect(areDisabled()).toEqual(buttons.map(() => true));
    if (isQuestion) {
      shown.option(1).focus();
    }
    await stored.give({ root: "root_1", path: "file-1.png" }, { status: 201 });
    await drawn();
    expect(host.querySelector("#question-text img")).not.toBeNull();
    expect(areDisabled()).toEqual(buttons.map(() => false));
    expect(document.activeElement).toBe(
      isQuestion
        ? shown.option(1)
        : host.querySelector("#question-text .staff-text-description input"),
    );
  },
);

/** platform/staff-interface/questions#Further kind chosen while a picture is stored */
test("a picture that is stored while its author looks for a further kind comes into the text, and what was opened stays open", async () => {
  const stored = heldAnswer();
  const requests = answerRequests((path) =>
    path === "/v1/question-files" ? stored.answer : { data: [] },
  );
  const shown = await open();
  const { host, labelled } = shown;
  await write(shown);
  const opened = host.querySelector("details");
  opened?.querySelector("summary")?.click();
  chooseFile(host.querySelector("#question-text"), "mars.png");
  await expect.poll(requests).toContain("/v1/question-files");
  const kind = labelled(ENGLISH.kind);
  await userEvent.selectOptions(kind, ENGLISH.moreKinds);
  await expect.element(page.getByRole("textbox")).not.toBeInTheDocument();
  await stored.give({ root: "root_1", path: "file-1.png" }, { status: 201 });
  await userEvent.selectOptions(kind, "several_answers");
  await drawn();
  expect(host.querySelector("#question-text img")).not.toBeNull();
  expect(opened?.isConnected).toBe(true);
  expect(opened?.open).toBe(true);
});

/** platform/questions#Text whose gaps are one question */
test("a question asks whether each answer is one of its own only once it has two right answers", async () => {
  const shown = await open();
  const { host, labelled } = shown;
  await write(shown);
  const { title, questions } = ENGLISH.standsFor;
  const row = () =>
    [...host.querySelectorAll("summary")].find((summary) =>
      summary.textContent.startsWith(title),
    )?.textContent;
  expect(row()).toBeUndefined();
  await userEvent.selectOptions(labelled(ENGLISH.kind), "several_answers");
  expect(labelled(ENGLISH.isRight(2)).checked).toBe(true);
  expect(row()).toBeUndefined();
  await userEvent.click(labelled(ENGLISH.isRight(1)));
  await expect.poll(row).toBe(`${title}${questions(1)}`);
});
