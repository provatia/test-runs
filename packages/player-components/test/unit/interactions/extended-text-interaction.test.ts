import type { QtiValue, ResponseId } from "@provatia/kernel-client";
import { MODALITIES, typeInto } from "@provatia/player-testing/modalities";
import { typeText } from "@provatia/player-testing/typing";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import {
  type ActiveSupports,
  NO_SUPPORTS,
} from "../../../src/accessibility/active-supports.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import { accessibleNodes, labelsOf } from "../../accessibility-tree.ts";
import { partOf, placeInteraction, type Placement } from "../../placed-item.ts";
import { turnedOn } from "../../supports.ts";
import { resizeViewport } from "../../viewport.ts";

/**
 * The fields of the extended text the item renderer shows for `markup`,
 * placed as `shown` asks.
 */
async function placeFields(markup: string, shown?: Placement) {
  const placed = await placeInteraction(
    markup,
    "provatia-extended-text-interaction",
    shown,
  );
  return {
    ...placed,
    fields: [
      ...(placed.component.shadowRoot?.querySelectorAll("textarea") ?? []),
    ],
  };
}

/**
 * player/rendering#Extended text
 */
test("several paragraphs typed are recorded with their line breaks, in a field of the expected lines named by the prompt", async () => {
  const { component, fields, reported } = await placeFields(
    itemMarkup(
      '<qti-extended-text-interaction response-identifier="RESPONSE" expected-lines="6"><qti-prompt>Explain why Mars looks red.</qti-prompt></qti-extended-text-interaction>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
    ),
  );
  const [field] = fields;
  if (!field) {
    throw new Error("the extended text shows no field");
  }
  expect(field.rows).toBe(6);
  expect(field.getAttribute("aria-labelledby")).toBe("prompt");
  expect(
    component.shadowRoot
      ?.querySelector("#prompt")
      ?.contains(component.shadowRoot.querySelector('slot[name="prompt"]')),
  ).toBe(true);
  await userEvent.type(
    field,
    "Mars looks red.{Enter}{Enter}Its dust holds iron.",
  );
  field.blur();
  expect(reported.get("RESPONSE")).toEqual({
    base: { string: "Mars looks red.\n\nIts dust holds iron." },
  });
});

/** player/rendering#Number whose point may mark thousands */
test("bound to a float in an Indonesian question, a number that may be two is not taken with a line break after it either", async () => {
  const { item, fields, reported } = await placeFields(
    itemMarkup(
      '<qti-extended-text-interaction response-identifier="RESPONSE" xml:lang="id"/>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="float"/>',
    ),
  );
  const [field] = fields;
  if (!field) {
    throw new Error("the extended text shows no field");
  }
  await userEvent.type(field, "1.500{Enter}");
  await item.readResponses();
  expect(reported.get("RESPONSE")).toEqual({ base: null });
  await userEvent.fill(field, "1500\n");
  await item.readResponses();
  expect(reported.get("RESPONSE")).toEqual({ base: { float: 1500 } });
});

test("bound to a container, a field is offered for each string max-strings allows, and each string typed is recorded", async () => {
  const { fields, reported } = await placeFields(
    itemMarkup(
      '<qti-extended-text-interaction response-identifier="RESPONSE" max-strings="3" min-strings="2" format="preformatted"/>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="ordered" base-type="string"/>',
    ),
  );
  expect(fields.map((field) => labelsOf(field)[0]?.text)).toEqual([
    "Answer 1",
    "Answer 2",
    "Answer 3",
  ]);
  expect(
    fields.every((field) => field.classList.contains("preformatted")),
  ).toBe(true);
  const [first, , third] = fields;
  if (!first || !third) {
    throw new Error("the extended text shows fewer fields");
  }
  await userEvent.type(first, "Phobos");
  await userEvent.type(third, "Deimos");
  third.blur();
  expect(reported.get("RESPONSE")).toEqual({
    list: { string: ["Phobos", "Deimos"] },
  });
});

/** The answers `component` shows as text, each with its name. */
function answersOf(component: Element): (string | undefined)[][] {
  return [
    ...(component.shadowRoot?.querySelectorAll('[part="answer"]') ?? []),
  ].map((answer) => [
    answer.ariaLabelledByElements
      ?.map((label) => label.textContent.trim())
      .join(" "),
    answer.textContent.trim(),
  ]);
}

/** player/rendering#Answer that is only read */
test("a response that is only read is text of the page, whole, named as its field was, and no field", async () => {
  const text = "Iron in the dust has rusted.\n\n".repeat(60).trim();
  const responses = { RESPONSE: { base: { string: text } } };
  const { component } = await placeInteraction(
    itemMarkup(
      '<qti-extended-text-interaction response-identifier="RESPONSE" expected-lines="3"/>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
    ),
    "provatia-extended-text-interaction",
    { responses, readOnly: true },
  );
  expect(answersOf(component)).toEqual([["Answer", text]]);
  expect(component.shadowRoot?.querySelector("textarea")).toBeNull();
  const answer = partOf(component, '[part="answer"]', "answer");
  expect(getComputedStyle(answer).borderStyle).toBe("none none none solid");
  // With its line breaks, and none before or after.
  expect(answer.innerText).toBe(text);
  expect(answer.clientHeight).toBeGreaterThan(1000);
  getSelection()?.selectAllChildren(answer);
  expect(getSelection()?.toString().trim()).toBe(text);
});

test("the strings of a container that are only read are shown without the fields left empty, and none as no answer", async () => {
  const markup = itemMarkup(
    '<qti-extended-text-interaction response-identifier="RESPONSE"><qti-prompt>Name the moons of Mars.</qti-prompt></qti-extended-text-interaction>',
    '<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="string"/>',
  );
  for (const [given, shown] of [
    [
      ["Phobos", "Deimos"],
      ["Answer 1 Phobos", "Answer 2 Deimos"],
    ],
    [[], ["Answer 1 No answer"]],
  ] as const) {
    const responses = { RESPONSE: { list: { string: [...given] } } };
    const { component } = await placeInteraction(
      markup,
      "provatia-extended-text-interaction",
      {
        responses,
        readOnly: true,
      },
    );
    expect(answersOf(component).map((parts) => parts.join(" "))).toEqual(shown);
  }
});

test("a field closed by a suspension stays a field of its height, and takes no text typed with the pointer, touch, or the keyboard", async () => {
  const text = "Iron in the dust has rusted. ".repeat(60);
  const responses = { RESPONSE: { base: { string: text } } };
  const { item, component, fields, reported } = await placeFields(
    itemMarkup(
      '<qti-extended-text-interaction response-identifier="RESPONSE" expected-lines="3"/>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
    ),
    { responses },
  );
  const [field] = fields;
  if (field === undefined) {
    throw new Error("the interaction shows no field");
  }
  const height = field.clientHeight;
  item.readOnly = true;
  await item.updateComplete;
  await component.updateComplete;
  for (const modality of MODALITIES) {
    await typeInto(field, "dust\n", modality);
  }
  expect([field.readOnly, field.isConnected, field.value]).toEqual([
    true,
    true,
    text,
  ]);
  expect(field.clientHeight).toBe(height);
  expect(reported).toEqual(new Map());
});

test("a class qti-height-lines-<n> gives the field n lines in place of the expected lines", async () => {
  const { fields } = await placeFields(
    itemMarkup(
      '<qti-extended-text-interaction class="qti-height-lines-15" response-identifier="RESPONSE" expected-lines="3"/>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
    ),
  );
  expect(fields[0]?.rows).toBe(15);
});

test("a field whose content gives no lines has room for a paragraph, and each of several for a sentence or two, in the look of a field whatever the format", async () => {
  for (const [attributes, cardinality, rows] of [
    ['format="preformatted"', "single", [8]],
    ['format="preformatted" max-strings="2"', "ordered", [3, 3]],
  ] as const) {
    const { fields } = await placeFields(
      itemMarkup(
        `<qti-extended-text-interaction response-identifier="RESPONSE" ${attributes}/>`,
        `<qti-response-declaration identifier="RESPONSE" cardinality="${cardinality}" base-type="string"/>`,
      ),
    );
    expect(fields.map((field) => field.rows)).toEqual(rows);
    for (const field of fields) {
      expect([...field.classList].sort()).toEqual([
        "preformatted",
        "provatia-field-control",
      ]);
    }
  }
});

test("a pattern mask the kernel names marks the field invalid until text is typed", async () => {
  const {
    item,
    fields: [field],
  } = await placeFields(
    itemMarkup(
      '<qti-extended-text-interaction response-identifier="RESPONSE" pattern-mask="[0-9]{1,3}"/>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
    ),
  );
  if (!field) {
    throw new Error("the extended text shows no field");
  }
  item.brokenConstraints = { ["RESPONSE" as ResponseId]: ["pattern_mask"] };
  await item.updateComplete;
  expect(field.getAttribute("aria-invalid")).toBe("true");
  await userEvent.type(field, "687");
  expect(field.hasAttribute("aria-invalid")).toBe(false);
});

test("the white space of a text is recorded as it was typed", async () => {
  // INT-121.
  const { fields, reported } = await placeFields(
    itemMarkup(
      '<qti-extended-text-interaction response-identifier="RESPONSE"/>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
    ),
  );
  const [field] = fields;
  if (!field) {
    throw new Error("the extended text shows no field");
  }
  const string = " Mars  looks\u00A0red.\n\tIts dust\u3000holds iron. ";
  await userEvent.fill(field, string);
  field.blur();
  expect(reported.get("RESPONSE")).toEqual({ base: { string } });
});

test("text of white space alone is no response", async () => {
  const { fields, reported } = await placeFields(
    itemMarkup(
      '<qti-extended-text-interaction response-identifier="RESPONSE"/>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
    ),
  );
  const [field] = fields;
  if (!field) {
    throw new Error("the extended text shows no field");
  }
  await userEvent.type(field, "  {Enter} ");
  field.blur();
  expect(reported.get("RESPONSE")).toEqual({ base: null });
});

test("text of the format xhtml is recorded as XHTML of paragraphs and line breaks, and shown again as text", async () => {
  const { component, fields, item, reported } = await placeFields(
    itemMarkup(
      '<qti-extended-text-interaction response-identifier="RESPONSE" format="xhtml"/>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
    ),
  );
  const [field] = fields;
  if (!field) {
    throw new Error("the extended text shows no field");
  }
  await userEvent.type(field, "Dust & iron{Enter}<rust>{Enter}{Enter}Red");
  field.blur();
  expect(reported.get("RESPONSE")).toEqual({
    base: { string: "<p>Dust &amp; iron<br/>&lt;rust&gt;</p><p>Red</p>" },
  });
  const recorded: Record<string, QtiValue> = {
    RESPONSE: { base: { string: "<p>Ice<br/>caps</p>" } },
  };
  item.responses = recorded;
  await item.updateComplete;
  await component.updateComplete;
  expect(component.shadowRoot?.querySelector("textarea")?.value).toBe(
    "Ice\ncaps",
  );
});

/** player/rendering#Text that is no number */
test("of several fields, the focus goes to the first whose text is not saved", async () => {
  const { item, fields } = await placeFields(
    itemMarkup(
      '<qti-extended-text-interaction response-identifier="RESPONSE" max-strings="3"/>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="integer"/>',
    ),
  );
  for (const [index, field] of fields.entries()) {
    await userEvent.fill(field, ["12", "twelve", "13"][index] ?? "");
  }
  await item.readResponses();
  await expect.poll(() => item.hasUnsaved).toBe(true);
  (document.activeElement as HTMLElement | null)?.blur();
  item.focusUnsaved();
  expect(fields.map((field) => field.matches(":focus"))).toEqual([
    false,
    true,
    false,
  ]);
});

test("bound to a container without max-strings, a field more than the strings typed is offered", async () => {
  const { component, fields, reported } = await placeFields(
    itemMarkup(
      '<qti-extended-text-interaction response-identifier="RESPONSE"/>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="string"/>',
    ),
  );
  expect(fields).toHaveLength(1);
  const [first] = fields;
  if (!first) {
    throw new Error("the extended text shows no field");
  }
  await userEvent.type(first, "Phobos");
  await component.updateComplete;
  const grown = [...(component.shadowRoot?.querySelectorAll("textarea") ?? [])];
  expect(grown.map((field) => labelsOf(field)[0]?.text)).toEqual([
    "Answer 1",
    "Answer 2",
  ]);
  const [, second] = grown;
  if (!second) {
    throw new Error("the extended text offers no second field");
  }
  await userEvent.type(second, "Deimos");
  second.blur();
  expect(reported.get("RESPONSE")).toEqual({
    list: { string: ["Phobos", "Deimos"] },
  });
});

/** player/accessibility#Spell checking activated */
/** player/accessibility#Spell checking not requested */
test.for([
  ["text-entry-interaction", "input"],
  ["extended-text-interaction", "textarea"],
] as const)(
  "the field of a %s is spell checked and corrected while the spell checker is on, and not otherwise, and never written on for the candidate",
  async ([interaction, field]) => {
    const checkingOf = async (supports: ActiveSupports) => {
      const { component } = await placeInteraction(
        itemMarkup(
          `<div><qti-${interaction} response-identifier="RESPONSE"/></div>`,
          '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
        ),
        `provatia-${interaction}`,
        { supports },
      );
      const shown = component.shadowRoot?.querySelector(field);
      return ["spellcheck", "autocorrect", "writingsuggestions"].map((each) =>
        shown?.getAttribute(each),
      );
    };
    expect(await checkingOf(NO_SUPPORTS)).toEqual(["false", "off", "false"]);
    expect(await checkingOf(turnedOn(["spell-checker-on-screen"]))).toEqual([
      "true",
      "on",
      "false",
    ]);
  },
);

test("a field the content names keeps that name over the prompt", async () => {
  const { component } = await placeInteraction(
    itemMarkup(
      '<qti-extended-text-interaction response-identifier="RESPONSE" aria-label="Your report"><qti-prompt>Describe Mars.</qti-prompt></qti-extended-text-interaction>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
    ),
    "provatia-extended-text-interaction",
  );
  const field = partOf(component, "textarea", "field");
  expect(field.getAttribute("aria-label")).toBe("Your report");
  expect(field.hasAttribute("aria-labelledby")).toBe(false);
});

/** A single string response, which every counter below is bound to. */
const STRING =
  '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>';

/** An extended text whose counter counts down from 200 characters. */
const COUNTED_DOWN = itemMarkup(
  '<qti-extended-text-interaction class="qti-counter-down" expected-length="200" response-identifier="RESPONSE"><qti-prompt>Describe Mars.</qti-prompt></qti-extended-text-interaction>',
  STRING,
);

/** An extended text whose counter counts words up. */
const WORDS_COUNTED = itemMarkup(
  '<qti-extended-text-interaction class="qti-counter-up" data-counter-unit="words" response-identifier="RESPONSE"><qti-prompt>Describe Mars.</qti-prompt></qti-extended-text-interaction>',
  STRING,
);

/** The text the counter beneath the field of `component` shows, if any. */
function counterOf(component: Element): string | undefined {
  return component.shadowRoot
    ?.querySelector('[part="counter"]')
    ?.textContent.replaceAll(/\s+/g, " ")
    .trim();
}

/** What the live region of `component` holds to announce. */
function announcementOf(component: Element): string | undefined {
  return component.shadowRoot
    ?.querySelector('[role="status"]')
    ?.textContent.trim();
}

/** The only field of an extended text placed for `markup`. */
async function placeField(markup: string, shown?: Placement) {
  const placed = await placeFields(markup, shown);
  const [field] = placed.fields;
  if (field === undefined) {
    throw new Error("the extended text shows no field");
  }
  return { ...placed, field };
}

/** Types `text` at the end of `field` a key at a time, 250 ms apart. */
function typeSlowly(field: HTMLTextAreaElement, text: string): void {
  for (const character of text) {
    typeText(field, character);
    vi.advanceTimersByTime(250);
  }
}

/** Has the page's timers advance only when a test says so. */
function fakeTimers(): void {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
}

/** player/rendering#Characters counted down */
test("a counter down shows how many characters of the expected length remain, spaces included", async () => {
  const { component, field } = await placeField(COUNTED_DOWN);
  expect(counterOf(component)).toBe("200 characters left");
  await userEvent.type(field, "Mars has two moons");
  expect(counterOf(component)).toBe("182 characters left");
});

/** player/rendering#Characters past the expected length */
test("past the expected length, the counter says how many characters the text is over, and the response holds them all", async () => {
  const { component, field, reported } = await placeField(COUNTED_DOWN);
  const text = "Iron. ".repeat(35).slice(0, 205);
  await userEvent.fill(field, text);
  field.blur();
  expect(counterOf(component)).toBe("5 characters over");
  expect(reported.get("RESPONSE")).toEqual({ base: { string: text } });
});

/** A response of the format `xhtml`. */
const HELLO = { RESPONSE: { base: { string: "<p>Hello</p>" } } };

/** player/rendering#Markup not counted */
test("a counter of the format xhtml counts the text of the markup alone, and no line break", async () => {
  const { component, field } = await placeField(
    itemMarkup(
      '<qti-extended-text-interaction class="qti-counter-up" format="xhtml" response-identifier="RESPONSE"/>',
      STRING,
    ),
    { responses: HELLO },
  );
  expect(counterOf(component)).toBe("5 characters");
  await userEvent.type(field, "{Enter}{Enter}Mars");
  expect(counterOf(component)).toBe("9 characters");
});

/** player/rendering#Interaction without a counter */
test("an interaction of neither counter class shows no counter and announces nothing", async () => {
  const { component, field } = await placeField(
    itemMarkup(
      '<qti-extended-text-interaction expected-length="200" data-counter-unit="words" response-identifier="RESPONSE"/>',
      STRING,
    ),
  );
  await userEvent.type(field, "Mars");
  expect(counterOf(component)).toBeUndefined();
  expect(announcementOf(component)).toBe("");
});

/**
 * player/rendering#Words counted up
 *
 * The test of interpretation INT-098 of the conformance suite.
 */
test("a counter up of the unit words counts what stands between spaces and line breaks", async () => {
  const { component, field } = await placeField(WORDS_COUNTED);
  expect(counterOf(component)).toBe("0 words");
  await userEvent.type(field, "Mars has  two{Enter}moons.");
  expect(counterOf(component)).toBe("4 words");
});

/** player/rendering#Counter read by a screen reader */
test("the count describes the field, and is announced once, a second after the last key", async () => {
  const { component, field } = await placeField(WORDS_COUNTED);
  fakeTimers();
  typeSlowly(field, "Mars has two moons");
  await component.updateComplete;
  expect(announcementOf(component)).toBe("");
  vi.advanceTimersByTime(750);
  await component.updateComplete;
  expect(announcementOf(component)).toBe("4 words");
  expect(await accessibleNodes()).toContainEqual({
    role: "textbox",
    name: "Describe Mars.",
    description: "4 words",
  });
});

/** player/rendering#Counter hidden */
test("a count hidden is neither shown, announced, nor a description, and shows what was typed once shown again", async () => {
  const { component, field } = await placeField(WORDS_COUNTED);
  const counter = partOf(component, '[part="counter"]', "counter");
  fakeTimers();
  counter.click();
  await component.updateComplete;
  expect(counterOf(component)).toBe("Show the count");
  typeSlowly(field, "Mars");
  vi.advanceTimersByTime(1000);
  await component.updateComplete;
  expect(announcementOf(component)).toBe("");
  expect(await accessibleNodes()).toContainEqual({
    role: "textbox",
    name: "Describe Mars.",
    description: "",
  });
  counter.click();
  await component.updateComplete;
  expect(counterOf(component)).toBe("1 word");
});

/** The two strings of a container. */
const MOONS = { RESPONSE: { list: { string: ["Phobos", "Deimos!"] } } };

test("each field of a container is described by its own count", async () => {
  const { component, fields } = await placeFields(
    itemMarkup(
      '<qti-extended-text-interaction class="qti-counter-up" max-strings="2" response-identifier="RESPONSE"/>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="ordered" base-type="string"/>',
    ),
    { responses: MOONS },
  );
  expect(
    fields.map((field) =>
      component.shadowRoot
        ?.getElementById(field.getAttribute("aria-describedby") ?? "")
        ?.textContent.replaceAll(/\s+/g, " ")
        .trim(),
    ),
  ).toEqual(["6 characters", "7 characters"]);
});

/**
 * The fields and the editing controls of an extended text that keeps its
 * written answer in its box, holding `text`, once its controls are shown.
 */
async function placeKept(text: string, attributes = "") {
  const responses = { RESPONSE: { base: { string: text } } };
  const placed = await placeFields(
    itemMarkup(
      `<qti-extended-text-interaction response-identifier="RESPONSE" data-clipboard="interaction"${attributes}><qti-prompt>Write to the manager.</qti-prompt></qti-extended-text-interaction>`,
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
    ),
    { responses },
  );
  const root = placed.component.shadowRoot;
  await expect
    .poll(() => root?.querySelectorAll('[part="editing"] button').length)
    .toBe(5);
  const [field] = placed.fields;
  if (!field || !root) {
    throw new Error("the extended text shows no field");
  }
  const control = (name: string): HTMLButtonElement => {
    const button = [...root.querySelectorAll("button")].find(
      (candidate) => candidate.textContent.trim() === name,
    );
    if (!button) {
      throw new Error(`the extended text shows no control ${name}`);
    }
    return button;
  };
  const message = () =>
    placed.component.querySelector('[slot="messages"]')?.textContent;
  return { ...placed, field, control, message };
}

/** A paste of `text` from the system's clipboard into `field`. */
function pasteEvent(text: string): ClipboardEvent {
  const data = new DataTransfer();
  data.setData("text/plain", text);
  return new ClipboardEvent("paste", {
    clipboardData: data,
    bubbles: true,
    cancelable: true,
    composed: true,
  });
}

/**
 * player/rendering#Paste from outside refused
 *
 * The test of interpretation INT-098 of the conformance suite. A paste the page
 * cancels leaves the field as it was (Clipboard API and events, 6.3).
 */
test("text pasted or dropped from outside a box that keeps its answer is refused, and a message says so until the candidate types", async () => {
  const { component, field, message } = await placeKept("Hello");
  field.focus();
  await userEvent.keyboard("{ControlOrMeta>}v{/ControlOrMeta}");
  await component.updateComplete;
  expect(message()).toBe("Only text of this answer can be pasted.");
  await userEvent.keyboard("!");
  await component.updateComplete;
  expect(message()).toBe("");
  await userEvent.keyboard("{Backspace}");
  expect(field.dispatchEvent(pasteEvent("Dear Sir"))).toBe(false);
  await component.updateComplete;
  expect(message()).toBe("Only text of this answer can be pasted.");
  const drop = new DragEvent("drop", {
    dataTransfer: new DataTransfer(),
    bubbles: true,
    cancelable: true,
    composed: true,
  });
  expect(field.dispatchEvent(drop)).toBe(false);
  expect(field.value).toBe("Hello");
});

/**
 * player/rendering#Copy kept inside the box
 *
 * Text reaches the system's clipboard only through a copy or a cut action
 * whose event is not cancelled; a cancelled one writes no item to it
 * (Clipboard API and events, 8.1, 8.2, and "write content to the
 * clipboard").
 */
test("text copied, cut, or dragged in a box that keeps its answer reaches nothing outside it", async () => {
  const { field } = await placeKept("We moved the meeting");
  const leaving: string[] = [];
  const record = (event: Event) => {
    if (!event.defaultPrevented) {
      leaving.push(event.type);
    }
  };
  for (const type of ["copy", "cut", "dragstart"]) {
    window.addEventListener(type, record);
    onTestFinished(() => window.removeEventListener(type, record));
  }
  field.focus();
  field.setSelectionRange(9, 20);
  await userEvent.keyboard("{ControlOrMeta>}c{/ControlOrMeta}");
  for (const type of ["copy", "cut"]) {
    field.dispatchEvent(
      new ClipboardEvent(type, {
        clipboardData: new DataTransfer(),
        bubbles: true,
        cancelable: true,
        composed: true,
      }),
    );
  }
  field.dispatchEvent(
    new DragEvent("dragstart", {
      bubbles: true,
      cancelable: true,
      composed: true,
    }),
  );
  expect(leaving).toEqual([]);
});

/** player/rendering#Interaction without the attribute */
test("text pasted into an extended text without data-clipboard is taken", async () => {
  const { component, fields } = await placeFields(
    itemMarkup(
      '<qti-extended-text-interaction response-identifier="RESPONSE"/>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
    ),
  );
  const [field] = fields;
  if (!field) {
    throw new Error("the extended text shows no field");
  }
  // A box that waited for the editing of a kept answer would take no
  // typing; one that had it would cancel the paste.
  expect(field.readOnly).toBe(false);
  expect(field.dispatchEvent(pasteEvent("Dear Sir"))).toBe(true);
  expect(component.shadowRoot?.querySelector('[part="editing"]')).toBeNull();
});

/** player/rendering#Cut and paste by the keyboard */
test("text cut with the control Cut is pasted at the caret with Control and V", async () => {
  const { field, reported } = await placeKept("first second ");
  field.focus();
  field.setSelectionRange(0, 6);
  // The controls stand above the box: Shift and Tab reach Redo, Undo,
  // Paste, Copy, then Cut.
  for (let step = 0; step < 5; step += 1) {
    await userEvent.tab({ shift: true });
  }
  await userEvent.keyboard("{Enter}");
  expect(field.value).toBe("second ");
  field.focus();
  field.setSelectionRange(7, 7);
  await userEvent.keyboard("{ControlOrMeta>}v{/ControlOrMeta}");
  expect(field.value).toBe("second first ");
  field.blur();
  expect(reported.get("RESPONSE")).toEqual({
    base: { string: "second first " },
  });
});

/** player/rendering#Controls on a narrow screen */
test("at 320 CSS pixels the five controls are in sight above the box, each a target of 44 by 44", async () => {
  await resizeViewport(320, 800);
  const { field, component } = await placeKept("Hello");
  const controls = [
    ...(component.shadowRoot?.querySelectorAll('[part="editing"] button') ??
      []),
  ];
  expect(controls.map((control) => control.textContent.trim())).toEqual([
    "Cut",
    "Copy",
    "Paste",
    "Undo",
    "Redo",
  ]);
  for (const control of controls) {
    const box = control.getBoundingClientRect();
    expect(box.left).toBeGreaterThanOrEqual(0);
    expect(box.right).toBeLessThanOrEqual(320);
    expect(box.width).toBeGreaterThanOrEqual(44);
    expect(box.height).toBeGreaterThanOrEqual(44);
    expect(box.bottom).toBeLessThanOrEqual(field.getBoundingClientRect().top);
  }
  expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(320);
});

/** player/rendering#Copy and paste by the menu of the browser */
test("the browser's own commands copy and paste what the box holds, as its controls do", async () => {
  const { component, field, message } = await placeKept("the meeting ");
  field.focus();
  field.setSelectionRange(0, 12);
  field.dispatchEvent(
    new ClipboardEvent("copy", {
      bubbles: true,
      cancelable: true,
      composed: true,
    }),
  );
  field.setSelectionRange(12, 12);
  expect(field.dispatchEvent(pasteEvent("Dear Sir"))).toBe(false);
  await component.updateComplete;
  expect(field.value).toBe("the meeting the meeting ");
  expect(message()).toBe("");
});

test("on a layout without Latin letters, the keys of the edits are those of a Latin one", async () => {
  const { field, control } = await placeKept("the meeting ");
  field.focus();
  field.setSelectionRange(0, 12);
  control("Copy").click();
  field.setSelectionRange(12, 12);
  const press = (key: string, code: string) =>
    field.dispatchEvent(
      new KeyboardEvent("keydown", {
        key,
        code,
        ctrlKey: true,
        bubbles: true,
        cancelable: true,
        composed: true,
      }),
    );
  // The letters of an Arabic layout.
  press("ر", "KeyV");
  expect(field.value).toBe("the meeting the meeting ");
  press("ئ", "KeyZ");
  expect(field.value).toBe("the meeting ");
});

/** player/rendering#Paste undone and done again */
test("a paste is taken back by Undo and made again by Redo", async () => {
  const { field, control } = await placeKept("We moved the meeting");
  field.focus();
  field.setSelectionRange(9, 20);
  control("Cut").click();
  expect(field.value).toBe("We moved ");
  control("Paste").click();
  expect(field.value).toBe("We moved the meeting");
  control("Undo").click();
  expect(field.value).toBe("We moved ");
  control("Redo").click();
  expect(field.value).toBe("We moved the meeting");
});

/** player/rendering#More changes than Undo keeps */
test("Undo takes back a hundred changes and no more", async () => {
  const { field, control } = await placeKept("a");
  field.focus();
  field.select();
  control("Cut").click();
  for (let pastes = 0; pastes < 102; pastes += 1) {
    control("Paste").click();
  }
  expect(field.value).toHaveLength(102);
  for (let presses = 0; presses < 103; presses += 1) {
    control("Undo").click();
  }
  expect(field.value).toBe("aa");
});

test("a run of typing is taken back at once, and Control with Z and with Y undo and redo it", async () => {
  const { field } = await placeKept("");
  await userEvent.type(field, "Dear Sir");
  await userEvent.keyboard("{ControlOrMeta>}z{/ControlOrMeta}");
  expect(field.value).toBe("");
  await userEvent.keyboard("{ControlOrMeta>}y{/ControlOrMeta}");
  expect(field.value).toBe("Dear Sir");
});

test("what is typed after a pause of a second is a run of its own, which Undo takes back alone", async () => {
  const { field, control } = await placeKept("");
  vi.useFakeTimers({ toFake: ["performance"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  // `userEvent.type` moves a faked clock on while its keys are on their way.
  field.focus();
  await userEvent.keyboard("Dear");
  vi.advanceTimersByTime(1000);
  await userEvent.keyboard(" Lady");
  vi.advanceTimersByTime(1001);
  await userEvent.keyboard(" and Sir");
  control("Undo").click();
  expect(field.value).toBe("Dear Lady");
  control("Undo").click();
  expect(field.value).toBe("");
});

test("Cut and Copy are available while text of the box is selected by the pointer, and not once the selection is gone", async () => {
  const { field, control } = await placeKept("Hello");
  // On the text: Firefox selects none of it by a press beside it.
  await userEvent.tripleClick(field, { position: { x: 24, y: 24 } });
  expect(field.selectionEnd - field.selectionStart).toBe(5);
  for (const name of ["Cut", "Copy"]) {
    await expect
      .poll(() => control(name).getAttribute("aria-disabled"))
      .toBe("false");
  }
  await userEvent.keyboard("{ArrowRight}");
  for (const name of ["Cut", "Copy"]) {
    await expect
      .poll(() => control(name).getAttribute("aria-disabled"))
      .toBe("true");
  }
});

test("in Indonesian, the controls and the refusal of a paste are in Indonesian", async () => {
  const { component, field, control, message } = await placeKept("Halo");
  component.locale = INDONESIAN;
  await expect
    .poll(() => control("Tempel").getAttribute("aria-keyshortcuts"))
    .toBe("Control+V Meta+V");
  const editing = component.shadowRoot?.querySelector('[part="editing"]');
  expect(editing?.getAttribute("aria-label")).toBe("Sunting jawaban");
  expect(editing?.getAttribute("lang")).toBe("id");
  expect(
    [...(editing?.querySelectorAll("button") ?? [])].map((button) =>
      button.textContent.trim(),
    ),
  ).toEqual(["Potong", "Salin", "Tempel", "Urungkan", "Ulangi"]);
  field.focus();
  await userEvent.keyboard("{ControlOrMeta>}v{/ControlOrMeta}");
  await component.updateComplete;
  expect(message()).toBe("Hanya teks dari jawaban ini yang dapat ditempel.");
});

test("while the attempt is suspended, the five controls and their keys are unavailable and change nothing", async () => {
  const { item, component, field, control, reported } =
    await placeKept("first second ");
  field.focus();
  field.setSelectionRange(0, 6);
  control("Copy").click();
  field.setSelectionRange(13, 13);
  control("Paste").click();
  item.readOnly = true;
  await item.updateComplete;
  await component.updateComplete;
  const names = ["Cut", "Copy", "Paste", "Undo", "Redo"];
  expect(
    names.map((name) => control(name).getAttribute("aria-disabled")),
  ).toEqual(names.map(() => "true"));
  for (const name of names) {
    control(name).click();
  }
  field.focus();
  await userEvent.keyboard("{ControlOrMeta>}v{/ControlOrMeta}");
  await userEvent.keyboard("{ControlOrMeta>}z{/ControlOrMeta}");
  expect(field.value).toBe("first second first ");
  item.readOnly = false;
  await item.updateComplete;
  await item.readResponses();
  expect(reported.get("RESPONSE")).toEqual({
    base: { string: "first second first " },
  });
});

/** player/rendering#Paste with nothing cut or copied */
test("Paste, Undo, and Redo with nothing to do are unavailable and change nothing", async () => {
  const { field, control } = await placeKept("Hello");
  for (const name of ["Paste", "Undo", "Redo"]) {
    expect(control(name).getAttribute("aria-disabled")).toBe("true");
  }
  field.focus();
  for (let step = 0; step < 3; step += 1) {
    await userEvent.tab({ shift: true });
  }
  expect(control("Paste").matches(":focus")).toBe(true);
  await userEvent.keyboard("{Enter}");
  expect(field.value).toBe("Hello");
});
