import { pressAt } from "@provatia/browser-testing/keys";
import type { QtiValue, ResponseId } from "@provatia/kernel-client";
import { activate, MODALITIES } from "@provatia/player-testing/modalities";
import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup, RESPONSE_DECLARATION } from "../../../samples/items.ts";
import { accessibleNodes, hostReadOnly } from "../../accessibility-tree.ts";
import {
  bodyRoot,
  partOf,
  placeInteraction,
  placeItem,
} from "../../placed-item.ts";
import { turnedOn } from "../../supports.ts";
import { resizeViewport } from "../../viewport.ts";

/** The declaration of `RESPONSE` as several identifiers. */
const MULTIPLE =
  '<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="identifier"/>';

/** The controls of the choice interaction the item renderer `item` shows. */
async function controls(
  item: ReturnType<typeof placeItem>,
): Promise<HTMLInputElement[]> {
  await item.updateComplete;
  return [
    ...(bodyRoot(item)
      .querySelector("provatia-choice-interaction")
      ?.shadowRoot?.querySelectorAll("input") ?? []),
  ];
}

/** The choices `identifiers`, each showing its identifier. */
function choicesOf(identifiers: readonly string[]): string {
  return identifiers
    .map(
      (identifier) =>
        `<qti-simple-choice identifier="${identifier}">${identifier}</qti-simple-choice>`,
    )
    .join("");
}

/** A choice interaction of two planets, any number of which are chosen. */
const PLANETS =
  '<qti-choice-interaction response-identifier="RESPONSE" max-choices="0"><qti-prompt>Which planets orbit inside the Earth\'s orbit?</qti-prompt><qti-simple-choice identifier="Mars">Mars</qti-simple-choice><qti-simple-choice identifier="Venus">Venus</qti-simple-choice></qti-choice-interaction>';

/** Six choices, the elements of compounds. */
const ELEMENTS = ["H", "He", "C", "O", "N", "Cl"];

/**
 * The controls of the choice interaction of the classes `classes` and the
 * choices `identifiers`, once rendered.
 */
async function controlsOf(
  classes: string,
  identifiers: readonly string[] = ELEMENTS,
): Promise<HTMLInputElement[]> {
  return controls(
    placeItem(
      itemMarkup(
        `<qti-choice-interaction class="${classes}" response-identifier="RESPONSE" max-choices="0">${choicesOf(identifiers)}</qti-choice-interaction>`,
        MULTIPLE,
      ),
    ),
  );
}

/** The control of the choice `identifier` of the choice interaction `component`. */
function inputOf(component: Element, identifier: string): HTMLInputElement {
  const found = component.shadowRoot?.querySelector<HTMLInputElement>(
    `input[data-choice-identifier="${identifier}"]`,
  );
  if (!found) {
    throw new Error(`the interaction shows no control of ${identifier}`);
  }
  return found;
}

/**
 * The box of each choice of the choice interaction of the classes
 * `classes` and the choices `identifiers`, by identifier, once rendered.
 */
async function choiceBoxes(
  classes: string,
  identifiers: readonly string[] = ELEMENTS,
): Promise<(identifier: string) => DOMRect> {
  const boxes = new Map(
    (await controlsOf(classes, identifiers)).map((control) => {
      const label = control.closest("label");
      if (label === null) {
        throw new Error("a choice's control is in no label");
      }
      return [
        control.dataset["choiceIdentifier"],
        label.getBoundingClientRect(),
      ];
    }),
  );
  return (identifier) => {
    const box = boxes.get(identifier);
    if (box === undefined) {
      throw new Error(`the interaction shows no choice ${identifier}`);
    }
    return box;
  };
}

/** The label of the first choice of the choice interaction of `classes`. */
async function firstLabel(classes: string): Promise<Element> {
  const [control] = await controlsOf(classes);
  const label = control?.parentElement?.querySelector(".choice-label");
  if (!label) {
    throw new Error("the first choice shows no label");
  }
  return label;
}

test("the interaction is a group named by its prompt, a choice's content carries the id, classes, and language the choice declares, and its control the ARIA attributes", async () => {
  const item = placeItem(
    itemMarkup(
      '<p id="note">Mars has two moons.</p><qti-choice-interaction response-identifier="RESPONSE" max-choices="2"><qti-prompt>Which planet is red?</qti-prompt><qti-simple-choice identifier="Mars" id="mars" class="planet" aria-label="Red planet" aria-describedby="note" xml:lang="en">Mars</qti-simple-choice></qti-choice-interaction>',
      MULTIPLE,
    ),
  );
  await controls(item);
  const content = bodyRoot(item).querySelector(
    'provatia-choice-interaction > [slot="choice-0"]',
  );
  expect(
    ["id", "class", "lang", "aria-label"].map((name) =>
      content?.getAttribute(name),
    ),
  ).toEqual(["mars", "planet", "en", null]);
  const nodes = await accessibleNodes();
  expect(nodes).toContainEqual(
    expect.objectContaining({ role: "group", name: "Which planet is red?" }),
  );
  expect(nodes).toContainEqual({
    role: "checkbox",
    name: "Red planet",
    description: "Mars has two moons. 1 of 1",
  });
});

/** player/accessibility#Choice reached by a screen reader user */
test("a checkbox is described by its choice's place among the choices", async () => {
  await controls(placeItem(itemMarkup(PLANETS, MULTIPLE)));
  expect(
    (await accessibleNodes()).filter(({ role }) => role === "checkbox"),
  ).toEqual([
    { role: "checkbox", name: "Mars", description: "1 of 2" },
    { role: "checkbox", name: "Venus", description: "2 of 2" },
  ]);
});

test("a radio button, whose group gives its place, is described by nothing the component adds", async () => {
  await controls(
    placeItem(
      itemMarkup(
        PLANETS.replace('max-choices="0"', 'max-choices="1"'),
        RESPONSE_DECLARATION,
      ),
    ),
  );
  expect(
    (await accessibleNodes()).filter(({ role }) => role === "radio"),
  ).toEqual([
    { role: "radio", name: "Mars", description: "" },
    { role: "radio", name: "Venus", description: "" },
  ]);
});

test("a role and a name content gives the interaction override those the component gives its host", async () => {
  const item = placeItem(
    itemMarkup(
      '<qti-choice-interaction response-identifier="RESPONSE" max-choices="2" id="planets" role="radiogroup" aria-label="Planets"><qti-prompt>Which planet is red?</qti-prompt><qti-simple-choice identifier="Mars">Mars</qti-simple-choice></qti-choice-interaction>',
      MULTIPLE,
    ),
  );
  await controls(item);
  expect(bodyRoot(item).querySelector("provatia-choice-interaction")?.id).toBe(
    "planets",
  );
  expect(await accessibleNodes()).toContainEqual(
    expect.objectContaining({ role: "radiogroup", name: "Planets" }),
  );
});

test("once max-choices are selected, the others stay focusable, are marked aria-disabled, and refuse activation", async () => {
  const item = placeItem(
    itemMarkup(
      `<qti-choice-interaction response-identifier="RESPONSE" max-choices="2">${choicesOf(["H", "He", "C"])}</qti-choice-interaction>`,
      MULTIPLE,
    ),
  );
  const responses: Record<string, QtiValue> = {
    RESPONSE: { list: { identifier: ["H", "He"] } },
  };
  item.responses = responses;
  const [, , other] = await controls(item);
  expect(other?.disabled).toBe(false);
  expect(other?.getAttribute("aria-disabled")).toBe("true");
  other?.click();
  expect(other?.checked).toBe(false);
});

/**
 * player/rendering#One choice replaced
 * INT-130
 */
test("one choice of a response that may hold several is a radio button, which the next choice replaces", async () => {
  const { component, reported } = await placeInteraction(
    itemMarkup(
      `<qti-choice-interaction response-identifier="RESPONSE">${choicesOf(["H", "He"])}</qti-choice-interaction>`,
      MULTIPLE,
    ),
    "provatia-choice-interaction",
  );
  expect(inputOf(component, "H").type).toBe("radio");
  await userEvent.click(inputOf(component, "H"));
  await userEvent.click(inputOf(component, "He"));
  expect(reported.get("RESPONSE")).toEqual({ list: { identifier: ["He"] } });
  await component.updateComplete;
  expect(inputOf(component, "H").checked).toBe(false);
});

/**
 * player/rendering#Message past the maximum
 */
test("a third choice of an interaction of max-choices 2 stays unselected, and the interaction announces its data-max-selections-message until the next change", async () => {
  const { component, reported } = await placeInteraction(
    itemMarkup(
      `<qti-choice-interaction response-identifier="RESPONSE" max-choices="2" data-max-selections-message="Choose at most two answers">${choicesOf(["H", "He", "C"])}</qti-choice-interaction>`,
      MULTIPLE,
    ),
    "provatia-choice-interaction",
  );
  const hydrogen = inputOf(component, "H");
  const helium = inputOf(component, "He");
  const carbon = inputOf(component, "C");
  for (const input of [hydrogen, helium, carbon]) {
    // The third is marked aria-disabled, which the candidate presses all
    // the same.
    await userEvent.click(input, { force: true });
  }
  expect(carbon.checked).toBe(false);
  expect(reported.get("RESPONSE")).toEqual({
    list: { identifier: ["H", "He"] },
  });
  await component.updateComplete;
  const messages = component.querySelector('[slot="messages"]');
  expect(messages?.textContent).toBe("Choose at most two answers");
  expect(messages?.getAttribute("aria-live")).toBe("polite");
  await userEvent.click(helium);
  await component.updateComplete;
  expect(messages?.textContent).toBe("");
});

test("read-only, checkboxes refuse the pointer, touch, and the keyboard, keep the response, and are marked aria-readonly", async () => {
  const responses = { RESPONSE: { list: { identifier: ["Mars"] } } };
  const { component, reported } = await placeInteraction(
    itemMarkup(PLANETS, MULTIPLE),
    "provatia-choice-interaction",
    { responses, readOnly: true },
  );
  const inputs = [...(component.shadowRoot?.querySelectorAll("input") ?? [])];
  for (const modality of MODALITIES) {
    for (const input of inputs) {
      await activate(input, modality);
    }
  }
  expect(inputs.map((input) => input.checked)).toEqual([true, false]);
  expect(component.response).toEqual(responses.RESPONSE);
  expect(reported).toEqual(new Map());
  expect(inputs.map((input) => input.getAttribute("aria-readonly"))).toEqual([
    "true",
    "true",
  ]);
});

test("read-only, radio buttons refuse the pointer, touch, and the keyboard, whose arrow keys move only the focus, and their group is read-only", async () => {
  const responses = { RESPONSE: { base: { identifier: "Mars" } } };
  const { component, reported } = await placeInteraction(
    itemMarkup(PLANETS, RESPONSE_DECLARATION),
    "provatia-choice-interaction",
    { responses, readOnly: true },
  );
  const mars = inputOf(component, "Mars");
  const venus = inputOf(component, "Venus");
  for (const modality of MODALITIES) {
    await activate(venus, modality);
  }
  expect(component.shadowRoot?.activeElement).toBe(venus);
  expect([mars.checked, venus.checked]).toEqual([true, false]);
  expect(component.response).toEqual(responses.RESPONSE);
  expect(reported).toEqual(new Map());
  expect(await accessibleNodes()).toContainEqual({
    role: "radiogroup",
    name: "Which planets orbit inside the Earth's orbit?",
    description: "",
  });
  expect(hostReadOnly(component)).toBe("true");
});

/**
 * player/rendering#Stacked choice orientation
 */
test("a choice interaction of the class qti-choices-stacking-3 lays its choices out in three columns, read row by row", async () => {
  await resizeViewport(768, 640);
  const box = await choiceBoxes("qti-choices-stacking-3");
  expect(new Set(["H", "He", "C"].map((choice) => box(choice).left)).size).toBe(
    3,
  );
  expect(new Set(["H", "He", "C"].map((choice) => box(choice).top)).size).toBe(
    1,
  );
  expect(box("O").left).toBe(box("H").left);
  expect(box("O").top).toBeGreaterThan(box("H").bottom);
});

test("on a narrow screen a stacking has as many columns as fit", async () => {
  await resizeViewport(320, 640);
  const box = await choiceBoxes("qti-choices-stacking-3");
  expect(box("He").top).toBe(box("H").top);
  expect(box("C").left).toBe(box("H").left);
  expect(box("C").top).toBeGreaterThan(box("H").bottom);
});

test("with the vertical orientation, the choices of a stacking are read column by column", async () => {
  await resizeViewport(768, 640);
  const box = await choiceBoxes(
    "qti-choices-stacking-3 qti-orientation-vertical",
  );
  expect(box("He").left).toBe(box("H").left);
  expect(box("He").top).toBeGreaterThan(box("H").bottom);
  expect(box("C").top).toBe(box("H").top);
  expect(new Set(["H", "C", "N"].map((choice) => box(choice).left)).size).toBe(
    3,
  );
});

test("the horizontal orientation lays a column out for each choice, up to five", async () => {
  await resizeViewport(768, 640);
  const three = await choiceBoxes("qti-orientation-horizontal", [
    "H",
    "He",
    "C",
  ]);
  expect(
    new Set(["H", "He", "C"].map((choice) => three(choice).top)).size,
  ).toBe(1);
  const six = await choiceBoxes("qti-orientation-horizontal");
  expect(
    new Set(["H", "He", "C", "O", "N"].map((choice) => six(choice).top)).size,
  ).toBe(1);
  expect(six("Cl").left).toBe(six("H").left);
});

test("a label class numbers the choices in its style, a suffix class follows the number, and qti-labels-none shows no label", async () => {
  const lettered = await firstLabel(
    "qti-labels-upper-alpha qti-labels-suffix-parenthesis",
  );
  expect(getComputedStyle(lettered, "::before").content).toBe(
    "counter(choice-label, upper-alpha)",
  );
  expect(getComputedStyle(lettered, "::after").content).toBe('")"');
  const numbered = await firstLabel("qti-labels-decimal");
  // CSS Object Model leaves out `decimal`, the default style of a counter.
  expect(getComputedStyle(numbered, "::before").content).toBe(
    "counter(choice-label)",
  );
  expect(getComputedStyle(numbered, "::after").content).toBe('"."');
  expect(getComputedStyle(await firstLabel("qti-labels-none")).display).toBe(
    "none",
  );
});

test("the label a class draws adds nothing to the name of its choice's control, as a suffix read alone would", async () => {
  placeItem(
    itemMarkup(
      '<qti-choice-interaction response-identifier="RESPONSE" max-choices="1" class="qti-labels-upper-alpha"><qti-simple-choice identifier="A">Mars</qti-simple-choice><qti-simple-choice identifier="B">Venus</qti-simple-choice></qti-choice-interaction>',
    ),
  );
  await expect
    .poll(async () =>
      (await accessibleNodes())
        .filter(({ role }) => role === "radio")
        .map(({ name }) => name),
    )
    .toEqual(["Mars", "Venus"]);
});

test("with qti-input-control-hidden, a control is transparent and stays focusable, and pressing its choice selects it", async () => {
  const [control] = await controlsOf("qti-input-control-hidden");
  if (control === undefined) {
    throw new Error("the interaction shows no control");
  }
  expect(getComputedStyle(control).opacity).toBe("0");
  // A key pressed first makes the focus one the keyboard gave, whatever a
  // test before did with the pointer.
  await userEvent.keyboard("{Shift}");
  control.focus();
  expect(control.matches(":focus-visible")).toBe(true);
  control.closest("label")?.click();
  expect(control.checked).toBe(true);
});

test("answer masking reveals a choice the candidate selected before", async () => {
  const item = placeItem(itemMarkup(PLANETS, MULTIPLE));
  item.responses = {
    ["RESPONSE" as ResponseId]: { list: { identifier: ["Venus"] } },
  };
  item.supports = turnedOn(["answer-masking"]);
  await item.updateComplete;
  const component = bodyRoot(item).querySelector("provatia-choice-interaction");
  await component?.updateComplete;
  const reveals = [
    ...(component?.shadowRoot?.querySelectorAll("[data-reveal]") ?? []),
  ].map((control) => control.getAttribute("data-reveal"));
  expect(reveals).toEqual(["Mars"]);
});

/** player/accessibility#Masked choices in their group */
test("masked choices keep their radio buttons in one group, each named by its place among four, and a masked choice is selected only once revealed", async () => {
  const { item, component, reported } = await placeInteraction(
    itemMarkup(
      `<qti-choice-interaction response-identifier="RESPONSE" max-choices="1">${choicesOf(["Mercury", "Venus", "Earth", "Mars"])}</qti-choice-interaction>`,
      RESPONSE_DECLARATION,
    ),
    "provatia-choice-interaction",
    { supports: turnedOn(["answer-masking"]) },
  );
  const radios = await controls(item);
  expect(
    radios.map((radio) => [radio.type, radio.name, radio.ariaLabel]),
  ).toEqual([
    ["radio", "choice", "Choice 1, hidden"],
    ["radio", "choice", "Choice 2, hidden"],
    ["radio", "choice", "Choice 3, hidden"],
    ["radio", "choice", "Choice 4, hidden"],
  ]);
  expect(
    (await accessibleNodes())
      .filter(({ role }) => role === "radio")
      .map(({ name }) => name),
  ).toEqual([
    "Choice 1, hidden",
    "Choice 2, hidden",
    "Choice 3, hidden",
    "Choice 4, hidden",
  ]);
  const venus = inputOf(component, "Venus");
  // The pointer presses a control marked aria-disabled, which Playwright
  // otherwise waits to be enabled.
  await userEvent.click(venus, { force: true });
  expect(reported.size).toBe(0);
  await userEvent.click(
    partOf(component, '[data-reveal="Venus"]', "control revealing Venus"),
  );
  await component.updateComplete;
  const revealed = await controls(item);
  expect(revealed.map((radio) => radio.ariaLabel)).toEqual([
    "Choice 1, hidden",
    null,
    "Choice 3, hidden",
    "Choice 4, hidden",
  ]);
  await userEvent.click(inputOf(component, "Venus"));
  expect(reported.get("RESPONSE")).toEqual({ base: { identifier: "Venus" } });
});

/** player/accessibility#Masked choice revealed by a double click */
test("a double click on the control that reveals a masked choice does not select it", async () => {
  const { component, reported } = await placeInteraction(
    itemMarkup(
      `<qti-choice-interaction response-identifier="RESPONSE">${choicesOf(["Mars", "Venus"])}</qti-choice-interaction>`,
      RESPONSE_DECLARATION,
    ),
    "provatia-choice-interaction",
    { supports: turnedOn(["answer-masking"]) },
  );
  await userEvent.dblClick(
    partOf(component, '[data-reveal="Venus"]', "control revealing Venus"),
  );
  expect(inputOf(component, "Venus").checked).toBe(false);
  expect(reported).toEqual(new Map());
});

/** player/accessibility#Masked choice revealed by a key pressed twice */
test("the space bar pressed twice on the control that reveals a masked choice does not select it, and pressed later does", async () => {
  const { component, reported } = await placeInteraction(
    itemMarkup(
      `<qti-choice-interaction response-identifier="RESPONSE">${choicesOf(["Mars", "Venus"])}</qti-choice-interaction>`,
      RESPONSE_DECLARATION,
    ),
    "provatia-choice-interaction",
    { supports: turnedOn(["answer-masking"]) },
  );
  partOf(component, '[data-reveal="Venus"]', "control revealing Venus").focus();
  const start = performance.now();
  pressAt(" ", start);
  await component.updateComplete;
  const venus = inputOf(component, "Venus");
  expect(component.shadowRoot?.activeElement).toBe(venus);
  pressAt(" ", start);
  expect([venus.checked, reported.size]).toEqual([false, 0]);
  pressAt(" ", performance.now() + DOUBLE_CLICK_MILLISECONDS + 1);
  expect(reported.get("RESPONSE")).toEqual({ base: { identifier: "Venus" } });
});

test("the choice shown as the default of its author is given once the candidate chooses it", async () => {
  const { component, reported } = await placeInteraction(
    itemMarkup(
      `<qti-choice-interaction response-identifier="RESPONSE">${choicesOf(["Mars", "Venus"])}</qti-choice-interaction>`,
      RESPONSE_DECLARATION,
    ),
    "provatia-choice-interaction",
    {
      responses: {
        ["RESPONSE" as ResponseId]: { base: { identifier: "Mars" } },
      },
    },
  );
  expect(reported.size).toBe(0);
  await userEvent.click(inputOf(component, "Mars"));
  expect(reported.get("RESPONSE")).toEqual({ base: { identifier: "Mars" } });
});
