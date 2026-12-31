// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";
import { pressEnterAt } from "@provatia/browser-testing/keys";
import { focusedElement } from "@provatia/browser-testing/shadow-roots";
import {
  activate,
  drag,
  MODALITIES,
} from "@provatia/player-testing/modalities";
import type { QtiValue } from "@provatia/kernel-client";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { handleOf, partOf, placeInteraction } from "../../placed-item.ts";
import { resizeViewport } from "../../viewport.ts";

/** An order interaction of three planets, carrying `attributes`. */
function planets(attributes = ""): string {
  return itemMarkup(
    `<qti-order-interaction response-identifier="RESPONSE"${attributes}><qti-prompt>Arrange the planets.</qti-prompt><qti-simple-choice identifier="A">Earth</qti-simple-choice><qti-simple-choice identifier="B">Mars</qti-simple-choice><qti-simple-choice identifier="C">Venus</qti-simple-choice></qti-order-interaction>`,
    '<qti-response-declaration identifier="RESPONSE" cardinality="ordered" base-type="identifier"/>',
  );
}

/** The identifiers of the rows of the list `list` of the component. */
function rows(component: HTMLElement, list: string): string[] {
  return [
    ...(component.shadowRoot?.querySelectorAll(`[data-list="${list}"] > li`) ??
      []),
  ].map((row) => (row as HTMLElement).dataset["choiceIdentifier"] ?? "");
}

/** The control `move` of the row of `identifier`. */
function control(
  component: HTMLElement,
  identifier: string,
  move: string,
): HTMLElement {
  return partOf(
    component,
    `[data-choice-identifier="${identifier}"] [data-move="${move}"]`,
    `control ${move} in the row of ${identifier}`,
  );
}

/**
 * player/rendering#Order
 */
test("moving a choice records the order, NULL before the first move, each control named with its choice", async () => {
  const { component, reported } = await placeInteraction(
    planets(),
    "provatia-order-interaction",
  );
  expect(rows(component, "answer")).toEqual(["A", "B", "C"]);
  expect(reported.has("RESPONSE")).toBe(false);
  const up = control(component, "C", "up");
  const names = (up.getAttribute("aria-labelledby") ?? "")
    .split(" ")
    .map((id) => component.shadowRoot?.getElementById(id));
  expect(names[0]).toBe(up);
  expect(names[1]?.querySelector("slot")?.assignedNodes()[0]?.textContent).toBe(
    "Venus",
  );
  await userEvent.click(up);
  await userEvent.click(control(component, "C", "up"));
  expect(reported.get("RESPONSE")).toEqual({
    list: { identifier: ["C", "A", "B"] },
  });
  await component.updateComplete;
  expect(control(component, "C", "up").getAttribute("aria-disabled")).toBe(
    "true",
  );
  await userEvent.click(control(component, "C", "down"));
  expect(reported.get("RESPONSE")).toEqual({
    list: { identifier: ["A", "C", "B"] },
  });
});

/** What the status of `component` says. */
function told(component: HTMLElement): string | undefined {
  return component.shadowRoot
    ?.querySelector('[role="status"]')
    ?.textContent.trim();
}

/** player/accessibility#Choice moved up by the keyboard */
test("the place that a choice is moved to is told, and where it is added", async () => {
  const { component } = await placeInteraction(
    planets(),
    "provatia-order-interaction",
  );
  await userEvent.click(control(component, "C", "up"));
  await expect.poll(() => told(component)).toBe("Venus, 2 of 3");
  await userEvent.click(control(component, "C", "up"));
  await expect.poll(() => told(component)).toBe("Venus, 1 of 3");
  const { component: subset } = await placeInteraction(
    planets(' min-choices="1"'),
    "provatia-order-interaction",
  );
  await userEvent.click(control(subset, "B", "add"));
  await expect.poll(() => told(subset)).toBe("Mars, 1 of 1");
});

/** player/rendering#Order that is right as it is presented */
test("an order that nobody has moved is said to be no answer yet, and is given as it stands by the control beneath it", async () => {
  const { component, reported } = await placeInteraction(
    planets(),
    "provatia-order-interaction",
  );
  const { order, answer } = ENGLISH.strings;
  const standing = partOf(component, ".standing", "words beneath the order");
  const take = partOf(component, "button.clear", "control beneath the order");
  expect(standing.textContent.trim()).toBe(order.untouched);
  expect(take.textContent.trim()).toBe(order.take);
  const start = performance.now();
  take.focus();
  // The second of two presses would clear what the first has given.
  for (let presses = 0; presses < 2; presses += 1) {
    pressEnterAt(start);
    await component.updateComplete;
  }
  expect(reported.get("RESPONSE")).toEqual({
    list: { identifier: ["A", "B", "C"] },
  });
  await expect.poll(() => told(component)).toBe(order.taken);
  expect(standing.textContent.trim()).toBe(order.taken);
  expect(take.textContent.trim()).toBe(answer.clear);
});

test("a subset of the choices, and an order that is only read, are said to be nothing", async () => {
  for (const [markup, isReadOnly] of [
    [planets(' min-choices="1"'), false],
    [planets(), true],
  ] as const) {
    const { component } = await placeInteraction(
      markup,
      "provatia-order-interaction",
      { readOnly: isReadOnly },
    );
    expect(component.shadowRoot?.querySelector(".standing")).toBeNull();
  }
});

test("in a narrow column the buttons of a choice stand below its words, and cover none of them", async () => {
  const { component } = await placeInteraction(
    planets(),
    "provatia-order-interaction",
  );
  // What a screen of 320 CSS pixels leaves between the edges of the player.
  component.style.width = "248px";
  const words = partOf(component, ".content", "words of a choice");
  const moves = partOf(component, ".moves", "buttons of a choice");
  expect(moves.getBoundingClientRect().top).toBeGreaterThanOrEqual(
    words.getBoundingClientRect().bottom,
  );
});

test("with min-choices, the candidate adds choices to the order up to max-choices, and takes them out", async () => {
  const { component, reported } = await placeInteraction(
    planets(' min-choices="1" max-choices="2"'),
    "provatia-order-interaction",
  );
  expect(rows(component, "answer")).toEqual([]);
  expect(rows(component, "choices")).toEqual(["A", "B", "C"]);
  await userEvent.click(control(component, "B", "add"));
  await userEvent.click(control(component, "C", "add"));
  expect(reported.get("RESPONSE")).toEqual({
    list: { identifier: ["B", "C"] },
  });
  await component.updateComplete;
  expect(control(component, "A", "add").getAttribute("aria-disabled")).toBe(
    "true",
  );
  control(component, "A", "add").click();
  await component.updateComplete;
  expect(rows(component, "answer")).toEqual(["B", "C"]);
  await userEvent.click(control(component, "B", "remove"));
  expect(reported.get("RESPONSE")).toEqual({ list: { identifier: ["C"] } });
});

test("read-only, a row refuses a drag of its handle and its controls refuse the pointer, touch, the keyboard, and tapping", async () => {
  const responses = { RESPONSE: { list: { identifier: ["B", "A"] } } };
  const { component, reported } = await placeInteraction(
    planets(' min-choices="1"'),
    "provatia-order-interaction",
    { responses, readOnly: true },
  );
  const list = partOf(component, '[data-list="answer"]', "list answer");
  const handle = partOf(
    component,
    '[data-choice-identifier="C"] .handle',
    "handle of the row of C",
  );
  for (const modality of MODALITIES) {
    if (modality === "pointer" || modality === "touch") {
      await drag(handle, list, modality);
    }
    for (const [identifier, move] of [
      ["C", "add"],
      ["A", "up"],
      ["B", "remove"],
    ] as const) {
      await activate(control(component, identifier, move), modality);
    }
  }
  for (const [identifier, move] of [
    ["C", "add"],
    ["A", "up"],
    ["B", "remove"],
  ] as const) {
    expect(
      control(component, identifier, move).getAttribute("aria-disabled"),
    ).toBe("true");
  }
  expect([rows(component, "answer"), rows(component, "choices")]).toEqual([
    ["B", "A"],
    ["C"],
  ]);
  expect(component.response).toEqual(responses.RESPONSE);
  expect(reported).toEqual(new Map());
});

test("a row dropped once the interaction became read-only stays where it was", async () => {
  const { item, component, reported } = await placeInteraction(
    planets(),
    "provatia-order-interaction",
  );
  const handle = partOf(
    component,
    '[data-choice-identifier="A"] .handle',
    "handle of the row of A",
  );
  handle.addEventListener(
    "gotpointercapture",
    () => {
      item.readOnly = true;
    },
    { once: true },
  );
  const last = partOf(component, '[data-choice-identifier="C"]', "row of C");
  await drag(handle, last, "pointer");
  await item.updateComplete;
  expect(rows(component, "answer")).toEqual(["A", "B", "C"]);
  expect(reported).toEqual(new Map());
});

test("the order shows the response recorded, the other choices after it", async () => {
  const { item, component } = await placeInteraction(
    planets(),
    "provatia-order-interaction",
  );
  const recorded: Record<string, QtiValue> = {
    RESPONSE: { list: { identifier: ["C", "B"] } },
  };
  item.responses = recorded;
  await item.updateComplete;
  expect(rows(component, "answer")).toEqual(["C", "B", "A"]);
});

test("the label classes number the places of the order, and qti-choices-top places the other choices above it", async () => {
  const { component } = await placeInteraction(
    planets(
      ' class="qti-labels-lower-alpha qti-labels-suffix-period qti-choices-top" min-choices="1" max-choices="3"',
    ),
    "provatia-order-interaction",
  );
  control(component, "B", "add").click();
  await component.updateComplete;
  const label = partOf(
    component,
    '[data-list="answer"] .choice-label',
    "label of a place in the order",
  );
  expect(getComputedStyle(label, "::before").content).toBe(
    "counter(choice-label, lower-alpha)",
  );
  const choices = partOf(component, '[data-list="choices"]', "list choices");
  const answer = partOf(component, '[data-list="answer"]', "list answer");
  expect(rows(component, "choices")).toEqual(["A", "C"]);
  expect(choices.querySelector(".choice-label")).toBeNull();
  expect(choices.getBoundingClientRect().top).toBeLessThan(
    answer.getBoundingClientRect().top,
  );
});

test("adding a choice to the order, or taking it out, keeps the focus on the choice's control in its new list", async () => {
  const { component } = await placeInteraction(
    planets(' min-choices="1"'),
    "provatia-order-interaction",
  );
  await userEvent.click(control(component, "B", "add"));
  await component.updateComplete;
  expect(component.shadowRoot?.activeElement).toBe(
    control(component, "B", "remove"),
  );
  await userEvent.click(control(component, "B", "remove"));
  await component.updateComplete;
  expect(component.shadowRoot?.activeElement).toBe(
    control(component, "B", "add"),
  );
});

test("moving a choice up or down with the keyboard keeps the focus on the control pressed, in the choice's new place", async () => {
  const { component } = await placeInteraction(
    planets(),
    "provatia-order-interaction",
  );
  control(component, "A", "down").focus();
  await userEvent.keyboard(" ");
  await component.updateComplete;
  expect(rows(component, "answer")).toEqual(["B", "A", "C"]);
  expect(component.shadowRoot?.activeElement).toBe(
    control(component, "A", "down"),
  );
  control(component, "C", "up").focus();
  await userEvent.keyboard(" ");
  await component.updateComplete;
  expect(rows(component, "answer")).toEqual(["B", "C", "A"]);
  expect(component.shadowRoot?.activeElement).toBe(
    control(component, "C", "up"),
  );
});

/** player/rendering#Order that the kernel holds */
test("as the question closes with another order than the one shown, the control pressed last keeps the focus", async () => {
  const { item, component } = await placeInteraction(
    planets(),
    "provatia-order-interaction",
  );
  const down = control(component, "A", "down");
  down.focus();
  await userEvent.keyboard("{Enter}{Enter}");
  await component.updateComplete;
  expect(rows(component, "answer")).toEqual(["B", "C", "A"]);
  const held: Record<string, QtiValue> = {
    RESPONSE: { list: { identifier: ["A", "B", "C"] } },
  };
  item.responses = held;
  item.readOnly = true;
  await item.updateComplete;
  await component.updateComplete;
  expect(rows(component, "answer")).toEqual(["A", "B", "C"]);
  expect(focusedElement()).toBe(down);
});

test("the controls of a row are marked with the locale's language", async () => {
  const { component } = await placeInteraction(
    planets(),
    "provatia-order-interaction",
  );
  expect(control(component, "A", "down").lang).toBe("en");
});

test("a row dropped where it was gives no order", async () => {
  const { component, reported } = await placeInteraction(
    planets(),
    "provatia-order-interaction",
  );
  const row = partOf(component, '[data-choice-identifier="B"]', "row of B");
  for (const modality of ["pointer", "touch"] as const) {
    await drag(handleOf(row), row, modality);
  }
  expect(rows(component, "answer")).toEqual(["A", "B", "C"]);
  expect(reported.has("RESPONSE")).toBe(false);
});

/** player/accessibility#Choice moved up two places */
test("Enter pressed twice at once moves a choice up two places, and adds a choice to the order without taking it out again", async () => {
  const whole = await placeInteraction(planets(), "provatia-order-interaction");
  const start = performance.now();
  control(whole.component, "C", "up").focus();
  for (let presses = 0; presses < 2; presses += 1) {
    pressEnterAt(start);
    await whole.component.updateComplete;
  }
  expect(rows(whole.component, "answer")).toEqual(["C", "A", "B"]);

  const { component } = await placeInteraction(
    planets(' min-choices="1"'),
    "provatia-order-interaction",
  );
  control(component, "B", "add").focus();
  for (let presses = 0; presses < 2; presses += 1) {
    pressEnterAt(start);
    await component.updateComplete;
  }
  expect(rows(component, "answer")).toEqual(["B"]);
});

/** The planets side by side, in a viewport `width` pixels wide. */
async function placeAcross(
  width: number,
  attributes = ' class="qti-orientation-horizontal"',
  direction = "ltr",
) {
  await resizeViewport(width, 896);
  const { component, reported } = await placeInteraction(
    planets(attributes).replace(
      /<qti-order-interaction.*<\/qti-order-interaction>/,
      `<div dir="${direction}">$&</div>`,
    ),
    "provatia-order-interaction",
  );
  return {
    component,
    order: () =>
      (
        reported.get("RESPONSE") as
          { list: { identifier: string[] } } | undefined
      )?.list.identifier,
    /** The words of the control `move` of `identifier`. */
    words: (identifier: string, move: string) =>
      control(component, identifier, move).textContent.trim(),
    /** The rows of the order from the left to the right, or as they stand. */
    lefts: () =>
      [...(component.shadowRoot?.querySelectorAll("ol > li") ?? [])].map(
        (row) => row.getBoundingClientRect().left,
      ),
  };
}

/** player/rendering#Order side by side */
test("side by side, a choice is moved to the left, and keeps the focus on the control pressed", async () => {
  const { component, lefts, order, words } = await placeAcross(1280);
  const [first = 0, second = 0, third = 0] = lefts();
  expect(first).toBeLessThan(second);
  expect(second).toBeLessThan(third);
  expect(["up", "down"].map((move) => words("C", move))).toEqual([
    "Left",
    "Right",
  ]);
  const left = control(component, "C", "up");
  left.focus();
  for (const expected of [
    ["A", "C", "B"],
    ["C", "A", "B"],
  ]) {
    await userEvent.keyboard("{Enter}");
    await component.updateComplete;
    expect(order()).toEqual(expected);
    expect(focusedElement()).toBe(left);
  }
});

/** player/rendering#Order without room side by side */
test("320 pixels wide, the choices of a horizontal order stand one under another, and move up and down", async () => {
  const { component, lefts, order, words } = await placeAcross(320);
  await expect.poll(() => new Set(lefts()).size).toBe(1);
  expect(["up", "down"].map((move) => words("B", move))).toEqual([
    "Up",
    "Down",
  ]);
  expect(component.scrollWidth).toBeLessThanOrEqual(component.clientWidth);
  await userEvent.click(control(component, "B", "up"));
  expect(order()).toEqual(["B", "A", "C"]);
  await userEvent.click(control(component, "B", "down"));
  expect(order()).toEqual(["A", "B", "C"]);
});

/** player/rendering#Order side by side from right to left */
test("from right to left, the first choice stands at the right, and moves to the left", async () => {
  const { component, lefts, order, words } = await placeAcross(
    1280,
    ' orientation="horizontal"',
    "rtl",
  );
  const [first = 0, second = 0, third = 0] = lefts();
  expect(first).toBeGreaterThan(second);
  expect(second).toBeGreaterThan(third);
  expect(["up", "down"].map((move) => words("A", move))).toEqual([
    "Right",
    "Left",
  ]);
  await userEvent.click(control(component, "A", "down"));
  expect(order()).toEqual(["B", "A", "C"]);
});

test.each([
  ["ltr", ["B", "C", "A"]],
  ["rtl", ["B", "A", "C"]],
])(
  "side by side, %s, a choice dropped on the right half of the last goes to the right of it",
  async (direction, expected) => {
    const { component, order } = await placeAcross(
      1280,
      ' class="qti-orientation-horizontal"',
      direction,
    );
    const [first, last] = ["A", "C"].map((identifier) =>
      partOf(component, `[data-choice-identifier="${identifier}"]`, "row"),
    ) as [HTMLElement, HTMLElement];
    await drag(handleOf(first), last, "pointer", { x: 0.9, y: 0.5 });
    expect(order()).toEqual(expected);
  },
);

test("a class of an orientation goes before the attribute", async () => {
  const { lefts } = await placeAcross(
    1280,
    ' class="qti-orientation-vertical" orientation="horizontal"',
  );
  expect(new Set(lefts()).size).toBe(1);
});
