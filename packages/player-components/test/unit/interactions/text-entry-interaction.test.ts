import { chromiumProtocol } from "@provatia/browser-testing/chromium-protocol";
import type { QtiValue, ResponseId } from "@provatia/kernel-client";
import { MODALITIES, typeInto } from "@provatia/player-testing/modalities";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { ResponseChangedEvent } from "../../../src/index.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import { accessibleNodes, labelsOf } from "../../accessibility-tree.ts";
import {
  bodyRoot,
  placeInteraction,
  type Placement,
} from "../../placed-item.ts";

/** The declaration of `RESPONSE` as a single value of `baseType`. */
function single(baseType: string): string {
  return `<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="${baseType}"/>`;
}

/** The field of the first text entry that `item` shows. */
function fieldOf(item: HTMLElement): HTMLInputElement {
  const field = bodyRoot(item)
    .querySelector("provatia-text-entry-interaction")
    ?.shadowRoot?.querySelector("input");
  if (!field) {
    throw new Error("the text entry shows no field");
  }
  return field;
}

/**
 * The field of the text entry the item renderer shows for `markup`, placed
 * as `shown` asks.
 */
async function placeField(markup: string, shown?: Placement) {
  const placed = await placeInteraction(
    markup,
    "provatia-text-entry-interaction",
    shown,
  );
  return { ...placed, field: fieldOf(placed.item) };
}

/**
 * player/rendering#Text entry
 */
test("the field is sized for the expected length and records the text typed", async () => {
  const { field, reported } = await placeField(
    itemMarkup(
      '<p>The highest volcano is <qti-text-entry-interaction response-identifier="RESPONSE" expected-length="10" placeholder-text="a name"/>.</p>',
      single("string"),
    ),
  );
  expect(field.size).toBe(10);
  expect(field.placeholder).toBe("a name");
  await userEvent.type(field, "Olympus Mons");
  field.blur();
  expect(reported.get("RESPONSE")).toEqual({
    base: { string: "Olympus Mons" },
  });
});

test("a decimal is recorded as it was typed, with a comma or a point, in either language", async () => {
  for (const locale of [ENGLISH, INDONESIAN]) {
    for (const typed of ["3,5", "3.5"]) {
      const { item, reported } = await placeField(
        itemMarkup(
          '<p>Its day lasts <qti-text-entry-interaction response-identifier="RESPONSE"/> hours.</p>',
          single("string"),
        ),
      );
      item.locale = locale;
      await item.updateComplete;
      const field = fieldOf(item);
      await userEvent.type(field, typed);
      field.blur();
      expect(reported.get("RESPONSE")).toEqual({ base: { string: typed } });
    }
  }
});

/** player/rendering#White space around a text entry */
test("the white space around the text typed is not recorded, and stays in the field while the candidate types on", async () => {
  // INT-121.
  const { item, field, reported } = await placeField(
    itemMarkup(
      '<p>The highest volcano is <qti-text-entry-interaction response-identifier="RESPONSE"/>.</p>',
      single("string"),
    ),
  );
  await userEvent.type(field, " Olympus ");
  await item.readResponses();
  const recorded = { base: { string: "Olympus" } };
  expect(reported.get("RESPONSE")).toEqual(recorded);
  item.responses = { ["RESPONSE" as ResponseId]: recorded };
  await item.updateComplete;
  expect(field.value).toBe(" Olympus ");
  await userEvent.type(field, "Mons ");
  await item.readResponses();
  expect(reported.get("RESPONSE")).toEqual({
    base: { string: "Olympus Mons" },
  });
  await userEvent.clear(field);
  await userEvent.type(field, "  ");
  await item.readResponses();
  expect(reported.get("RESPONSE")).toEqual({ base: null });
});

/** player/rendering#White space between the words of a text entry */
test("spaces, tabs, and no-break spaces between two words are recorded as one space, an ideographic space as typed, and all of them stay in the field", async () => {
  // INT-121.
  const { item, field, reported } = await placeField(
    itemMarkup(
      '<p>The highest volcano is <qti-text-entry-interaction response-identifier="RESPONSE"/>.</p>',
      single("string"),
    ),
  );
  for (const [typed, string] of [
    ["Olympus  Mons", "Olympus Mons"],
    ["Olympus\u00A0Mons", "Olympus Mons"],
    [" Mons \u202FOlympus\tMons ", "Mons Olympus Mons"],
    ["\u5C71\u3000\u5DDD", "\u5C71\u3000\u5DDD"],
  ] as const) {
    await userEvent.fill(field, typed);
    await item.readResponses();
    const recorded = { base: { string } };
    expect(reported.get("RESPONSE")).toEqual(recorded);
    item.responses = { ["RESPONSE" as ResponseId]: recorded };
    await item.updateComplete;
    expect(field.value).toBe(typed);
  }
});

test("the white space around a number typed is in neither the string captured nor the record", async () => {
  const { field, reported } = await placeField(
    itemMarkup(
      '<p>A year lasts <qti-text-entry-interaction response-identifier="RESPONSE" string-identifier="TYPED"/> days.</p>',
      `${single("integer")}${single("string").replace("RESPONSE", "TYPED")}`,
    ),
  );
  await userEvent.type(field, "687 ");
  field.blur();
  expect(reported.get("TYPED")).toEqual({ base: { string: "687" } });
  expect(reported.get("RESPONSE")).toEqual({ base: { integer: 687 } });

  const record = await placeField(
    itemMarkup(
      '<p>Mars is <qti-text-entry-interaction response-identifier="RESPONSE"/> m/s².</p>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="record"/>',
    ),
  );
  await userEvent.type(record.field, "3.7 ");
  record.field.blur();
  expect(record.reported.get("RESPONSE")).toEqual({
    record: [{ name: "stringValue", base: { string: "3.7" } }],
  });
});

/** player/rendering#Text entry on a phone */
test("the keyboard of a phone is asked to capitalise nothing by itself", async () => {
  const { field } = await placeField(
    itemMarkup(
      '<p>Now is the <qti-text-entry-interaction response-identifier="RESPONSE"/> of our discontent.</p>',
      single("string"),
    ),
  );
  expect(field.getAttribute("autocapitalize")).toBe("off");
});

test("a number typed is recorded for a numeric response, and the text as typed for the response string-identifier names", async () => {
  const { field, reported } = await placeField(
    itemMarkup(
      '<p>A year lasts <qti-text-entry-interaction response-identifier="RESPONSE" string-identifier="TYPED" base="16"/> days.</p>',
      `${single("integer")}${single("string").replace("RESPONSE", "TYPED")}`,
    ),
  );
  await userEvent.type(field, "2af");
  field.blur();
  expect(reported.get("RESPONSE")).toEqual({
    base: { integer: 687 },
  });
  expect(reported.get("TYPED")).toEqual({
    base: { string: "2af" },
  });
});

test("the text as typed is reported before the number it reads as", async () => {
  const { item, field } = await placeField(
    itemMarkup(
      '<p>A year on Mars lasts <qti-text-entry-interaction response-identifier="RESPONSE" string-identifier="TYPED"/> Earth days.</p>',
      `${single("integer")}${single("string").replace("RESPONSE", "TYPED")}`,
    ),
  );
  const reports: [string, QtiValue | undefined][] = [];
  item.addEventListener(ResponseChangedEvent.type, (event) => {
    reports.push([event.identifier, event.value]);
  });
  await userEvent.type(field, "06");
  field.blur();
  expect(reports).toEqual([
    ["TYPED", { base: { string: "06" } }],
    ["RESPONSE", { base: { integer: 6 } }],
  ]);
});

test("the field shows the response recorded, and keeps the text as typed while the candidate types", async () => {
  const { item, field } = await placeField(
    itemMarkup(
      '<p>A year lasts <qti-text-entry-interaction response-identifier="RESPONSE"/> days.</p>',
      single("integer"),
    ),
  );
  const recorded: Record<string, QtiValue> = {
    RESPONSE: { base: { integer: 687 } },
  };
  item.responses = recorded;
  await item.updateComplete;
  expect(field.value).toBe("687");
  await userEvent.clear(field);
  await userEvent.type(field, "0687");
  await item.updateComplete;
  expect(field.value).toBe("0687");
});

test("read-only, the field is readonly and takes no text typed with the pointer, touch, or the keyboard, nor composed", async () => {
  const responses = { RESPONSE: { base: { string: "Olympus Mons" } } };
  const { component, field, reported } = await placeField(
    itemMarkup(
      '<p>The highest volcano is <qti-text-entry-interaction response-identifier="RESPONSE"/>.</p>',
      single("string"),
    ),
    { responses, readOnly: true },
  );
  expect(field.readOnly).toBe(true);
  for (const modality of MODALITIES) {
    await typeInto(field, " Tharsis", modality);
  }
  field.focus();
  expect(component.shadowRoot?.activeElement).toBe(field);
  // An input method composes text through events a page cannot cancel.
  await chromiumProtocol().send("Input.imeSetComposition", {
    text: "山",
    selectionStart: 1,
    selectionEnd: 1,
  });
  await chromiumProtocol().send("Input.insertText", { text: "山" });
  expect(field.value).toBe("Olympus Mons");
  expect(component.response).toEqual(responses.RESPONSE);
  expect(reported).toEqual(new Map());
});

test("a pattern mask the kernel names marks the field invalid and describes it by the interaction's message, after the descriptions content gives it", async () => {
  const { item, field } = await placeField(
    itemMarkup(
      '<p id="unit">In hours.</p><p>A day on Mars lasts <qti-text-entry-interaction response-identifier="RESPONSE" pattern-mask="[0-9]{2}" data-patternmask-message="Write a number of two digits" aria-describedby="unit"/> hours.</p>',
      single("string"),
    ),
  );
  item.brokenConstraints = { ["RESPONSE" as ResponseId]: ["pattern_mask"] };
  await item.updateComplete;
  expect(field.getAttribute("aria-invalid")).toBe("true");
  expect(
    field.ariaDescribedByElements?.map((element) => element.textContent),
  ).toEqual(["In hours.", "Write a number of two digits"]);
  await userEvent.type(field, "24");
  expect(field.hasAttribute("aria-invalid")).toBe(false);
  expect(
    field.ariaDescribedByElements?.map((element) => element.textContent),
  ).toEqual(["In hours."]);
});

test("the message of a field anywhere in a line stays within the content, on a page of any width", async () => {
  const { item, component } = await placeField(
    itemMarkup(
      '<p><span id="before"/><qti-text-entry-interaction response-identifier="RESPONSE" expected-length="2" pattern-mask="[0-9]{2}" data-patternmask-message="Write a number of two digits"/></p>',
      single("string"),
    ),
  );
  const before = bodyRoot(item).querySelector("#before");
  for (const [width, indents] of [
    [320, [0, 60, 130, 200, 260]],
    [480, [0, 200, 380]],
  ] as const) {
    item.setAttribute("style", `width: ${width}px`);
    for (const indent of indents) {
      before?.setAttribute(
        "style",
        `display: inline-block; width: ${indent}px`,
      );
      item.brokenConstraints = {};
      await item.updateComplete;
      item.brokenConstraints = { ["RESPONSE" as ResponseId]: ["pattern_mask"] };
      await item.updateComplete;
      await component.updateComplete;
      const message = component
        .querySelector('[slot="messages"]')
        ?.getBoundingClientRect();
      const content = item.getBoundingClientRect();
      const place = `${indent} of ${width}`;
      expect(message?.height, place).toBeGreaterThan(0);
      expect(message?.left, place).toBeGreaterThanOrEqual(content.left);
      expect(message?.right, place).toBeLessThanOrEqual(content.right);
    }
  }
});

test("the field carries the ARIA attributes of the interaction, and the locale's name when they give none", async () => {
  const { field: named } = await placeField(
    itemMarkup(
      '<p><qti-text-entry-interaction response-identifier="RESPONSE" aria-label="Name of the volcano"/></p>',
      single("string"),
    ),
  );
  expect(named.getAttribute("aria-label")).toBe("Name of the volcano");
  const { item, field } = await placeField(
    itemMarkup(
      '<p><qti-text-entry-interaction response-identifier="RESPONSE"/></p>',
      single("string"),
    ),
  );
  expect(labelsOf(field)).toEqual([{ text: "Answer", language: "en" }]);
  item.locale = INDONESIAN;
  await item.updateComplete;
  const shown = bodyRoot(item)
    .querySelector("provatia-text-entry-interaction")
    ?.shadowRoot?.querySelector("input");
  expect(shown === null || shown === undefined ? [] : labelsOf(shown)).toEqual([
    { text: INDONESIAN.strings.answer.label, language: "id" },
  ]);
});

/** player/accessibility#Several gaps without a name */
test("of several gaps in one item, each that the content does not name is named by its place among all of them, in either language", async () => {
  const { item } = await placeField(
    itemMarkup(
      `<p><qti-text-entry-interaction response-identifier="RESPONSE"/>
        <qti-inline-choice-interaction response-identifier="R2"><qti-inline-choice identifier="X">red</qti-inline-choice></qti-inline-choice-interaction>
        <qti-text-entry-interaction response-identifier="R3" aria-label="Year"/>
        <qti-text-entry-interaction response-identifier="R4"/></p>`,
      single("string") +
        single("identifier").replace("RESPONSE", "R2") +
        single("string").replace("RESPONSE", "R3") +
        single("string").replace("RESPONSE", "R4"),
    ),
  );
  const names = async () =>
    (await accessibleNodes())
      .filter(({ role }) => role === "textbox" || role === "combobox")
      .map(({ name }) => name);
  expect(await names()).toEqual([
    "Answer 1 of 4",
    "Answer 2 of 4",
    "Year",
    "Answer 4 of 4",
  ]);
  item.locale = INDONESIAN;
  await item.updateComplete;
  expect(await names()).toEqual([
    "Jawaban 1 dari 4",
    "Jawaban 2 dari 4",
    "Year",
    "Jawaban 4 dari 4",
  ]);
});

test("the interaction's host carries its id and ARIA attributes, and an ID reference reaches the field as the element of the content it names", async () => {
  const { component } = await placeField(
    itemMarkup(
      '<p id="hint">Name a volcano on Mars.</p><p><qti-text-entry-interaction id="volcano" response-identifier="RESPONSE" aria-label="Volcano" aria-describedby="hint"/></p>',
      single("string"),
    ),
  );
  expect(component.id).toBe("volcano");
  expect(component.getAttribute("aria-describedby")).toBe("hint");
  expect(await accessibleNodes()).toContainEqual({
    role: "textbox",
    name: "Volcano",
    description: "Name a volcano on Mars.",
  });
});

test("a class qti-input-width-<n> sizes the field for n characters in place of the expected length", async () => {
  const { component, field } = await placeField(
    itemMarkup(
      '<p>Four of the eight pieces are <qti-text-entry-interaction class="qti-input-width-4" response-identifier="RESPONSE" expected-length="15"/> of the pie.</p>',
      single("string"),
    ),
  );
  expect(field.size).toBe(4);
  expect(component.classList.contains("qti-input-width-4")).toBe(true);
  expect(field.getBoundingClientRect().width).toBe(
    component.getBoundingClientRect().width,
  );
});

test("a class qti-writing-orientation-vertical-rl lays the field out in vertical writing", async () => {
  const { component } = await placeField(
    itemMarkup(
      '<p>答えは<qti-text-entry-interaction class="qti-writing-orientation-vertical-rl" response-identifier="RESPONSE"/>です。</p>',
      single("string"),
    ),
  );
  expect(getComputedStyle(component).writingMode).toBe("vertical-rl");
});

test("a role content gives the interaction leaves the field a text box", async () => {
  await placeField(
    itemMarkup(
      '<p><qti-text-entry-interaction response-identifier="RESPONSE" role="note" aria-label="Volcano"/></p>',
      single("string"),
    ),
  );
  expect(await accessibleNodes()).toContainEqual(
    expect.objectContaining({ role: "textbox", name: "Volcano" }),
  );
});

test("a number recorded in base 16 is shown in base 16", async () => {
  const { component, field, item } = await placeField(
    itemMarkup(
      '<p><qti-text-entry-interaction response-identifier="RESPONSE" base="16"/></p>',
      single("integer"),
    ),
  );
  const recorded: Record<string, QtiValue> = {
    RESPONSE: { base: { integer: 255 } },
  };
  item.responses = recorded;
  await item.updateComplete;
  await component.updateComplete;
  expect(field.value).toBe("ff");
});

/** What the text entries of `item` say beside their fields. */
function said(item: HTMLElement): (string | null)[] {
  return Array.from(
    bodyRoot(item).querySelectorAll('[slot="messages"]'),
    ({ textContent }) => textContent,
  );
}

/** An item in `language` with a field bound to a number of `baseType`. */
function numberIn(language: string, baseType: string, more = ""): string {
  return itemMarkup(
    `<p>Mars is <qti-text-entry-interaction response-identifier="RESPONSE"${more}/> m/s².</p>`,
    `${single(baseType)}<qti-response-declaration identifier="TYPED" cardinality="single" base-type="string"/>`,
  ).replace("<qti-item-body", `<qti-item-body xml:lang="${language}"`);
}

const { answer: ANSWER } = ENGLISH.strings;

/**
 * player/rendering#Text that is no number
 * player/rendering#Whole number written with a mark of thousands
 */
test("text that is not the number asked for is said not to be saved, until it is changed", async () => {
  for (const [baseType, typed, hint, refusal, next] of [
    ["float", "3,7", ANSWER.number, ANSWER.notNumber, "3.7"],
    ["integer", "1.540", "", ANSWER.notWhole("1500"), "1540"],
  ] as const) {
    const { item, field, component, reported } = await placeField(
      numberIn("en", baseType),
    );
    expect(said(item)).toEqual([hint]);
    await userEvent.type(field, typed);
    await item.readResponses();
    expect(reported.get("RESPONSE")).toEqual({ base: null });
    await expect.poll(() => said(item)).toEqual([refusal]);
    expect(item.hasUnsaved).toBe(true);
    expect(field.ariaInvalid).toBe("true");
    await userEvent.clear(field);
    await expect.poll(() => said(item)).toEqual([hint]);
    expect(item.hasUnsaved).toBe(false);
    await userEvent.type(field, next);
    await item.readResponses();
    await component.updateComplete;
    expect(reported.get("RESPONSE")).not.toEqual({ base: null });
    expect(said(item)).toEqual([hint]);
    expect(item.hasUnsaved).toBe(false);
    expect(field.ariaInvalid).toBeNull();
    item.remove();
  }
});

/** player/rendering#Text that is no number */
test.each([ENGLISH, INDONESIAN])(
  "each number that the words beside a field give as an example is taken, in $language",
  async ({ language, strings }) => {
    const { number, notNumber, notWhole } = strings.answer;
    for (const [baseType, words] of [
      ["float", number],
      ["float", notNumber],
      ["integer", notWhole("1500")],
    ] as const) {
      const { item, field, reported } = await placeField(
        numberIn(language, baseType),
      );
      const examples = words.match(/\d[\d.,]*\d/g) ?? [];
      expect(examples).toContain("1500");
      for (const example of examples) {
        await userEvent.fill(field, example);
        await item.readResponses();
        expect(reported.get("RESPONSE")).toEqual({
          base: { [baseType]: Number(example) },
        });
      }
      item.remove();
    }
  },
);

/** player/rendering#Whole number of a question in another number base */
test.each([
  ["2", "12", "10111011100"],
  ["16", "5g", "5dc"],
])(
  "the example beside a field for a whole number in base %s is one that the field takes",
  async (base, typed, example) => {
    const { item, field, reported } = await placeField(
      numberIn("en", "integer", ` base="${base}"`),
    );
    await userEvent.fill(field, typed);
    await item.readResponses();
    await expect.poll(() => said(item)).toEqual([ANSWER.notWhole(example)]);
    await userEvent.fill(field, example);
    await item.readResponses();
    expect(reported.get("RESPONSE")).toEqual({ base: { integer: 1500 } });
    await expect.poll(() => said(item)).toEqual([""]);
  },
);

/** player/rendering#Number whose point may mark thousands */
test.each([
  ["id", ENGLISH, "1.500", "1500", "1.5"],
  ["en", INDONESIAN, "-3.142", "-3142", "-3.1420"],
] as const)(
  "in %s, a number that may be two is not taken, the text of its string-identifier neither, until it is written as one of them",
  async (language, locale, typed, whole, decimal) => {
    const { item, reported } = await placeField(
      numberIn(language, "float", ' string-identifier="TYPED"'),
    );
    item.locale = locale;
    await item.updateComplete;
    const typeAnew = async (text: string) => {
      await userEvent.fill(fieldOf(item), text);
      await item.readResponses();
      return [reported.get("RESPONSE"), reported.get("TYPED")];
    };
    expect(await typeAnew(typed)).toEqual([{ base: null }, { base: null }]);
    await expect
      .poll(() => said(item))
      .toEqual([locale.strings.answer.twoNumbers(whole, decimal)]);
    for (const written of [whole, decimal, "0.500", "1.50", "15.0000"]) {
      expect(await typeAnew(written)).toEqual([
        { base: { float: Number(written) } },
        { base: { string: written } },
      ]);
    }
  },
);

const NUMBER_FIELD = ' data-takes="number"';

/** player/rendering#Answer with a unit in a field for a number */
test("a field for the text of a number takes no other text, and says how a number is written", async () => {
  const { item, field, reported } = await placeField(
    numberIn("id", "string", `${NUMBER_FIELD} string-identifier="TYPED"`),
  );
  expect(said(item)).toEqual([ANSWER.number]);
  for (const typed of [
    "\u00bd",
    "1/2",
    "1 1/2",
    "50%",
    "2,5 cm",
    "Rp 2,5",
    "2,5.",
    "=2,5",
    "- - 2,5",
    "12 34",
    "13.84,74",
    "1.384.",
    "3.000.000.5",
    "2\u00b2",
    "\u2461",
    "\u0e52.\u0e55",
    "dua",
    ",",
  ]) {
    await userEvent.fill(field, typed);
    await item.readResponses();
    expect(reported.get("RESPONSE"), typed).toEqual({ base: null });
    expect(reported.get("TYPED"), typed).toEqual({ base: null });
    await expect.poll(() => said(item)).toEqual([ANSWER.notNumber]);
    expect(item.hasUnsaved).toBe(true);
  }
  for (const typed of [
    "2,5",
    "2.5",
    ",5",
    "5.",
    "+2,5",
    "- 2,5",
    "\u2212\u00a02,5",
    "1.234,5",
    "1,234.5",
    "1234 567,5",
    "1.234 567,5",
    "1 234567.5",
    "1  384,7",
    "+ 2,5",
    "3.000.000",
    "3,000,000",
    "3.000000",
    "-3.000,000",
    "\uff11\uff13\uff18\uff14\uff0e\uff17\uff14",
    "\u0661\u066c\u0663\u0668\u0664\u066b\u0665",
    "\u06f2\u066b\u06f5",
  ]) {
    await userEvent.fill(field, typed);
    await item.readResponses();
    expect(reported.get("RESPONSE")).toEqual({
      base: { string: typed.replaceAll(/\s+/g, " ") },
    });
    await expect.poll(() => said(item)).toEqual([ANSWER.number]);
    expect(item.hasUnsaved).toBe(false);
  }
});

/** player/rendering#Comma that may mark thousands */
test.each([
  ["id", ENGLISH, "1.500", "1500", "1.5"],
  ["en", ENGLISH, "1,500", "1500", "1.5"],
  ["en", INDONESIAN, "3.142", "3142", "3.1420"],
  ["ja", ENGLISH, "\uff11\uff0c\uff15\uff10\uff10", "1500", "1.5"],
] as const)(
  "in %s, a field for the text of a number asks which of two is meant",
  async (language, locale, typed, whole, decimal) => {
    const { item, reported } = await placeField(
      numberIn(language, "string", NUMBER_FIELD),
    );
    item.locale = locale;
    await item.updateComplete;
    await userEvent.fill(fieldOf(item), typed);
    await item.readResponses();
    expect(reported.get("RESPONSE")).toEqual({ base: null });
    await expect
      .poll(() => said(item))
      .toEqual([locale.strings.answer.twoNumbers(whole, decimal)]);
    for (const written of [whole, decimal]) {
      await userEvent.fill(fieldOf(item), written);
      await item.readResponses();
      expect(reported.get("RESPONSE")).toEqual({ base: { string: written } });
    }
  },
);

test("a decimal comma that parts no thousands in either language is asked of nobody", async () => {
  const { item, reported } = await placeField(
    numberIn("id", "string", NUMBER_FIELD),
  );
  item.locale = INDONESIAN;
  await item.updateComplete;
  await userEvent.fill(fieldOf(item), "3,142");
  await item.readResponses();
  expect(reported.get("RESPONSE")).toEqual({ base: { string: "3,142" } });
});

test("a field that is not said to take a number keeps any text", async () => {
  for (const more of ["", ' data-takes="date"']) {
    const { item, field, reported } = await placeField(
      numberIn("id", "string", more),
    );
    expect(said(item)).toEqual([""]);
    for (const typed of ["1.500", "2,5 cm"]) {
      await userEvent.fill(field, typed);
      await item.readResponses();
      expect(reported.get("RESPONSE")).toEqual({ base: { string: typed } });
    }
    expect(said(item)).toEqual([""]);
    item.remove();
  }
});

test("a number with three decimals is taken where a point marks no thousands", async () => {
  const { item, field, reported } = await placeField(numberIn("en", "float"));
  await userEvent.type(field, "3.142");
  await item.readResponses();
  expect(reported.get("RESPONSE")).toEqual({ base: { float: 3.142 } });
});

test("an answer that another page has given takes the place of text that is no number, and of what was said of it", async () => {
  const { item, field } = await placeField(numberIn("en", "float"));
  await userEvent.type(field, "3,7");
  await item.readResponses();
  await expect.poll(() => said(item)).toEqual([ANSWER.notNumber]);
  item.responses = { ["RESPONSE" as ResponseId]: { base: { float: 3.7 } } };
  await expect.poll(() => field.value).toBe("3.7");
  expect(said(item)).toEqual([ANSWER.number]);
  expect(item.hasUnsaved).toBe(false);
});

/** player/rendering#How a number is written */
test("the first field of an item that takes a number says how one is written, within the content on a page of any width, and one only read does not", async () => {
  const markup = itemMarkup(
    '<p><span id="before"/><qti-text-entry-interaction response-identifier="RESPONSE" expected-length="2"/></p><p><qti-text-entry-interaction response-identifier="SECOND"/></p>',
    `${single("float")}${single("float").replace("RESPONSE", "SECOND")}`,
  );
  const { item, field, component } = await placeField(markup);
  expect(said(item)).toEqual([ANSWER.number, ""]);
  expect(
    field.ariaDescribedByElements?.map(({ textContent }) => textContent),
  ).toEqual([ANSWER.number]);
  const hint = component.querySelector('[slot="messages"]');
  const before = bodyRoot(item).querySelector("#before");
  for (const width of [480, 320]) {
    before?.setAttribute(
      "style",
      `display: inline-block; width: ${String(width - 60)}px`,
    );
    item.setAttribute("style", `width: ${String(width)}px`);
    await expect
      .poll(() => hint?.getBoundingClientRect().right)
      .toBeLessThanOrEqual(item.getBoundingClientRect().right);
    expect(hint?.getBoundingClientRect().left).toBeGreaterThanOrEqual(
      item.getBoundingClientRect().left,
    );
  }
  const read = await placeInteraction(
    markup,
    "provatia-text-entry-interaction",
    { readOnly: true },
  );
  expect(said(read.item)).toEqual(["", ""]);
});

test("a response given again as it was, as the item is retrieved again, leaves the text as typed", async () => {
  const { item, field } = await placeField(
    itemMarkup(
      '<p>A year lasts <qti-text-entry-interaction response-identifier="RESPONSE"/> days.</p>',
      single("integer"),
    ),
  );
  await userEvent.type(field, "0687");
  await item.readResponses();
  item.responses = { ["RESPONSE" as ResponseId]: { base: { integer: 687 } } };
  await item.updateComplete;
  await new Promise(requestAnimationFrame);
  expect(field.value).toBe("0687");
});

/** The dashes that the text entry of `component` shows. */
function dashesOf(component: Element): string | undefined {
  return component.shadowRoot?.querySelector(".left")?.textContent;
}

/** Whether `element` is drawn. */
function isSeen(element: Element): boolean {
  return getComputedStyle(element).visibility === "visible";
}

/** The word "blossoms" with its last `characters` missing. */
function missing(characters: number, more = ""): string {
  return itemMarkup(
    `<p>In spring the tree blo<qti-text-entry-interaction response-identifier="RESPONSE" expected-length="${String(characters)}" data-length-hint="dashes"${more}/>.</p>`,
    single("string"),
  );
}

/** player/rendering#Dashes for missing characters */
test("a dash stands for each expected character that is not typed, and returns when one is deleted", async () => {
  // INT-123.
  const { component, field, item, reported } = await placeField(
    missing(5, ' placeholder-text="ending"'),
  );
  expect(dashesOf(component)).toBe("_ _ _ _ _");
  expect(field.placeholder).toBe("");
  await userEvent.type(field, "sso");
  await item.updateComplete;
  expect(dashesOf(component)).toBe("_ _");
  await userEvent.type(field, "{Backspace}");
  await item.updateComplete;
  expect(dashesOf(component)).toBe("_ _ _");
  // The space that a phone adds is left out of the response (INT-121).
  await userEvent.type(field, " ");
  await item.updateComplete;
  expect(dashesOf(component)).toBe("_ _ _");
  await item.readResponses();
  expect(reported.get("RESPONSE")).toEqual({ base: { string: "ss" } });
});

/** player/rendering#More characters than dashes */
test("a text longer than its dashes is taken whole", async () => {
  const { component, field, item, reported } = await placeField(missing(2));
  await userEvent.type(field, "ssoms");
  await item.readResponses();
  expect(dashesOf(component)).toBe("");
  expect(reported.get("RESPONSE")).toEqual({ base: { string: "ssoms" } });
});

/** player/rendering#Dashes read by a screen reader */
test("the number of characters expected describes a field with dashes, which are not read, in the locale's language", async () => {
  const { item } = await placeField(missing(5, ' aria-label="Rest of blo"'));
  const described = (description: string) =>
    expect.objectContaining({
      role: "textbox",
      name: "Rest of blo",
      description,
    }) as unknown;
  const nodes = await accessibleNodes();
  expect(nodes).toContainEqual(described("5 characters"));
  expect(JSON.stringify(nodes)).not.toContain("_");
  item.locale = INDONESIAN;
  await item.updateComplete;
  expect(await accessibleNodes()).toContainEqual(described("5 karakter"));
});

test("a field shows no dashes without the hint, with another value of it, or for a length outside 1 to 20", async () => {
  for (const attributes of [
    'expected-length="5"',
    'expected-length="5" data-length-hint="dots"',
    'data-length-hint="dashes"',
    'expected-length="0" data-length-hint="dashes"',
    'expected-length="21" data-length-hint="dashes"',
  ]) {
    const { component, field, item } = await placeField(
      itemMarkup(
        `<p><qti-text-entry-interaction response-identifier="RESPONSE" ${attributes}/></p>`,
        single("string"),
      ),
    );
    expect(dashesOf(component), attributes).toBeUndefined();
    expect(field.ariaDescribedByElements, attributes).toBeNull();
    item.remove();
  }
});

test("the dashes stand where the text typed ends, within the field, at 320 pixels and in either direction", async () => {
  for (const [direction, typed] of [
    ["ltr", "mmmmm"],
    ["rtl", "\u0645\u0645\u0645"],
  ] as const) {
    const { component, field, item } = await placeField(missing(20));
    item.setAttribute("style", "width: 320px");
    item.setAttribute("dir", direction);
    const boxOf = (selector: string) => {
      const box = component.shadowRoot
        ?.querySelector(selector)
        ?.getBoundingClientRect();
      if (box === undefined) {
        throw new Error(`the text entry has no ${selector}`);
      }
      return box;
    };
    const isWithin = () => {
      const dashes = boxOf(".left");
      const box = field.getBoundingClientRect();
      return dashes.left >= box.left && dashes.right <= box.right;
    };
    expect(isWithin(), direction).toBe(true);
    const before = boxOf(".left");
    await userEvent.type(field, typed);
    await item.updateComplete;
    const after = boxOf(".left");
    if (direction === "ltr") {
      expect(after.left).toBeGreaterThan(before.left);
    } else {
      expect(after.right).toBeLessThan(before.right);
    }
    expect(isWithin(), direction).toBe(true);
    item.remove();
  }
});

test("a field with dashes stands in its line as one without them", async () => {
  const { item } = await placeField(
    itemMarkup(
      '<p>A <qti-text-entry-interaction response-identifier="RESPONSE" expected-length="2"/> B <qti-text-entry-interaction response-identifier="OTHER" expected-length="2" data-length-hint="dashes"/></p>',
      `${single("string")}${single("string").replace("RESPONSE", "OTHER")}`,
    ),
  );
  const tops = [
    ...bodyRoot(item).querySelectorAll("provatia-text-entry-interaction"),
  ].map(
    ({ shadowRoot }) =>
      shadowRoot?.querySelector("input")?.getBoundingClientRect().top,
  );
  expect(tops).toHaveLength(2);
  expect(tops[1]).toBe(tops[0]);
});

/** player/rendering#Dashes without room */
test("the number of characters stands in the place of dashes that have no room, and goes when they have it", async () => {
  const { component, field, item } = await placeField(missing(20));
  item.setAttribute("style", "width: 320px; font-size: 32px");
  const number = component.shadowRoot?.querySelector("#expected-length");
  const dashes = component.shadowRoot?.querySelector(".left");
  if (!number || !dashes) {
    throw new Error("the text entry shows no dashes");
  }
  const shown = () => [number.checkVisibility(), isSeen(dashes)];
  await expect.poll(shown).toEqual([true, false]);
  expect(number.textContent).toBe("20 characters");
  expect(item.scrollWidth).toBeLessThanOrEqual(320);
  item.setAttribute("style", "width: 960px");
  await expect.poll(shown).toEqual([false, true]);
  item.setAttribute("style", "width: 320px");
  await expect.poll(shown).toEqual([false, true]);
  await userEvent.type(field, "W".repeat(18));
  await expect.poll(shown).toEqual([true, false]);
  // Nothing is left to say of a text that has every character.
  await userEvent.type(field, "WWWW");
  await expect.poll(() => number.checkVisibility()).toBe(false);
});

test("in forced colours a field with dashes has one frame", async () => {
  await chromiumProtocol().send("Emulation.setEmulatedMedia", {
    features: [{ name: "forced-colors", value: "active" }],
  });
  try {
    const { component, field } = await placeField(missing(5));
    const dashes = component.shadowRoot?.querySelector(".dashes");
    if (!dashes) {
      throw new Error("the text entry shows no dashes");
    }
    expect(getComputedStyle(field).borderStyle).toBe("solid");
    expect(getComputedStyle(dashes).borderStyle).toBe("none");
  } finally {
    await chromiumProtocol().send("Emulation.setEmulatedMedia", {
      features: [],
    });
  }
});
