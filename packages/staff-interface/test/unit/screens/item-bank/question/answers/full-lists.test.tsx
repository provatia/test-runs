/** The lists of a question at the most entries they take. */
import type { Question } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH } from "../../../../../../src/locales/question/english.ts";
import { buttonOf, drawn, press } from "../../../../../support.tsx";
import { contentPage, open, stored } from "../support.tsx";

import PLATFORM from "../../../../../../../../docs/platform-api/openapi.json" with { type: "json" };

const { Labels, OneAnswer, Parts, Places, Statements } =
  PLATFORM.components.schemas;

/** The most of each that the platform takes, where its description says so. */
const MOST = {
  options: OneAnswer.properties.options.maxItems,
  words: Labels.properties.bank.maxItems,
  parts: Parts.properties.parts.maxItems,
  matches: Statements.properties.columns.maxItems,
  places: Places.properties.places.maxItems,
};

/** `count` of what `each` makes of a number from 1. */
function many<Value>(
  count: number,
  each: (number: number) => Value,
): readonly Value[] {
  return Array.from({ length: count }, (_, index) => each(index + 1));
}

const COMMON = { language: "en", text: "<p>Which?</p>", points: 1 } as const;
const line = (number: number) => ({
  id: `L${String(number)}`,
  text: `Line ${String(number)}`,
});
const { atMost, atMostMatches } = ENGLISH;

/** Lists that lack one entry, the button that adds it, and what it then says. */
const LISTS: Readonly<Record<string, readonly [Question, string, string]>> = {
  options: [
    {
      ...COMMON,
      kind: "one_answer",
      options: many(MOST.options - 1, line),
      right: "L1",
    },
    ENGLISH.add,
    atMost(MOST.options),
  ],
  "accepted answers": [
    { ...COMMON, kind: "typed", answer: "text", accepted: many(19, String) },
    ENGLISH.addAccepted,
    atMost(20),
  ],
  "words of a bank": [
    {
      ...COMMON,
      kind: "gaps",
      text: '<p>Mars <span id="g1"></span> red.</p>',
      filled: "from_bank",
      bank: many(MOST.words - 1, line),
      gaps: [{ id: "g1", right: "L1" }],
    },
    ENGLISH.addWord,
    atMost(MOST.words),
  ],
  parts: [
    {
      language: "en",
      kind: "parts",
      parts: many(MOST.parts - 1, (number) => ({
        id: `p${String(number)}`,
        kind: "typed",
        text: "<p>Which?</p>",
        answer: "text",
        accepted: ["Mars"],
        points: 1,
      })),
    },
    ENGLISH.addPart,
    atMost(MOST.parts),
  ],
  "columns of statements": [
    {
      ...COMMON,
      kind: "statements",
      columns: many(4, line),
      statements: [{ id: "S1", text: "Red", right: ["L1"] }],
    },
    ENGLISH.addColumn,
    atMost(5),
  ],
  "matches of pairs": [
    {
      ...COMMON,
      kind: "statements",
      as_pairs: true,
      columns: many(MOST.matches - 1, line),
      statements: [{ id: "S1", text: "Red", right: ["L1"] }],
    },
    ENGLISH.addExtra,
    atMostMatches(MOST.matches),
  ],
  translations: [
    {
      ...COMMON,
      kind: "typed",
      text: '<p>Which is <span data-catalog-idref="h1">red</span>?</p>',
      answer: "text",
      accepted: ["Mars"],
      help: [
        {
          id: "h1",
          translations:
            "ar de es fr hi it ja jv ko ms nl pl pt ru su th tr vi zh"
              .split(" ")
              .map((language) => ({ language, text: "x" })),
        },
      ],
    },
    ENGLISH.help.add,
    atMost(20),
  ],
};

/** The page that changes `question`, with everything on it open. */
async function openChange(question: Question, label: string) {
  contentPage(1, (path) =>
    path.startsWith("/v1/questions/itm_2")
      ? { ...stored(1), question }
      : undefined,
  );
  const { host } = await open("/item-bank/itm_2/revision");
  const isShown = () =>
    [...host.querySelectorAll("button")].some(
      ({ textContent }) => textContent === label,
    );
  await expect.poll(isShown).toBe(true);
  for (const details of host.querySelectorAll("details")) {
    details.open = true;
  }
  await drawn();
  const button = buttonOf(host, label);
  return {
    host,
    button,
    /** What a screen reader says of the button after its name. */
    said: () =>
      document.getElementById(button.getAttribute("aria-describedby") ?? "")
        ?.textContent,
    entries: () => host.querySelectorAll("[role=textbox], input").length,
  };
}

/** platform/staff-interface/questions#Twentieth option */
test.for(Object.entries(LISTS))(
  "the button that adds the last of the %s keeps the focus, says how many there may be, and adds no more",
  async ([, [question, label, most]]) => {
    const { host, button, said, entries } = await openChange(question, label);
    expect(said()).toBeUndefined();
    button.focus();
    press(button);
    await drawn();
    expect(document.activeElement).toBe(button);
    expect(said()).toBe(most);
    expect(
      [...host.querySelectorAll("[role=status]")].map(
        ({ textContent }) => textContent,
      ),
    ).toContain(most);
    const full = entries();
    press(button);
    await drawn();
    expect(entries()).toBe(full);
  },
);

test("a picture with as many places as it may have says so, and takes none of either shape", async () => {
  const { onPicture } = ENGLISH;
  const { host, button, said, entries } = await openChange(
    {
      ...COMMON,
      kind: "places",
      picture: { file: "a.png", description: "Mars", width: 400, height: 200 },
      places: many(MOST.places - 1, (number) => ({
        id: `P${String(number)}`,
        name: `Place ${String(number)}`,
        shape: "rectangle",
        left: 1,
        top: 1,
        width: 9,
        height: 9,
      })),
      right: ["P1"],
    },
    onPicture.addCircle,
  );
  expect(said()).toBeUndefined();
  press(button);
  await drawn();
  expect(document.activeElement).not.toBe(document.body);
  expect(said()).toBe(atMost(MOST.places));
  const full = entries();
  press(buttonOf(host, onPicture.addRectangle));
  await drawn();
  expect(entries()).toBe(full);
});

test("a match that cannot be added to an entry says why, where it is offered", async () => {
  const [pairs, label, most] = LISTS["matches of pairs"] ?? [];
  if (pairs === undefined || label === undefined) {
    throw new Error("no list is of matches");
  }
  const { host, button } = await openChange(pairs, label);
  press(button);
  await drawn();
  const more = buttonOf(host, ENGLISH.moreAbout(ENGLISH.entry(1)));
  more.click();
  await drawn();
  const add = buttonOf(host, ENGLISH.addMatch);
  press(add);
  await drawn();
  expect(add.closest("[popover]")?.matches(":popover-open")).toBe(true);
  expect(add.parentElement?.textContent).toContain(most);
});
