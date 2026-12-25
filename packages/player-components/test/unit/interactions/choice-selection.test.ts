import { expect, test } from "vitest";

import {
  keyedChoice,
  markSelection,
  selectionAfter,
  selectionRules,
} from "../../../src/interactions/choice-selection.ts";

/** A choice interaction with the attribute `max-choices` of `maxChoices`. */
function interactionOf(maxChoices?: string): Element {
  const interaction = document.createElement("qti-choice-interaction");
  if (maxChoices !== undefined) {
    interaction.setAttribute("max-choices", maxChoices);
  }
  return interaction;
}

/** A keydown of `key`, which a test reads as prevented or not. */
function keydown(key: string): KeyboardEvent {
  return new KeyboardEvent("keydown", { key, cancelable: true });
}

test("max-choices defaults to 1, and multiple cardinality allows several choices", () => {
  expect(selectionRules(interactionOf(), "single")).toEqual({
    allowsMultiple: false,
    maxChoices: 1,
  });
  expect(selectionRules(interactionOf("3"), "multiple")).toEqual({
    allowsMultiple: true,
    maxChoices: 3,
  });
});

test("one choice to select replaces the one selected", () => {
  const rules = selectionRules(interactionOf(), "single");
  expect(selectionAfter(["A"], "B", rules)).toEqual(["B"]);
  expect(selectionAfter(["A"], "A", rules)).toEqual(["A"]);
});

test("among several, a choice is added or taken out, and one beyond max-choices is refused", () => {
  const rules = selectionRules(interactionOf("2"), "multiple");
  expect(selectionAfter(["A"], "B", rules)).toEqual(["A", "B"]);
  expect(selectionAfter(["A", "B"], "A", rules)).toEqual(["B"]);
  expect(selectionAfter(["A", "B"], "C", rules)).toBeUndefined();
});

test("max-choices of 0 sets no limit on the choices selected", () => {
  const rules = selectionRules(interactionOf("0"), "multiple");
  expect(selectionAfter(["A", "B", "C"], "D", rules)).toEqual([
    "A",
    "B",
    "C",
    "D",
  ]);
});

test("radio buttons keep the selected one alone in the order of focus, and a full selection disables the checkboxes not selected", () => {
  const [a, b, c] = ["A", "B", "C"].map(() => document.createElement("div"));
  if (!a || !b || !c) {
    throw new Error("no choices");
  }
  const choices = [
    [a, "A"],
    [b, "B"],
    [c, "C"],
  ] as const;
  markSelection(
    choices,
    ["B"],
    selectionRules(interactionOf(), "single"),
    true,
  );
  expect(choices.map(([element]) => element.getAttribute("role"))).toEqual([
    "radio",
    "radio",
    "radio",
  ]);
  expect(choices.map(([element]) => element.tabIndex)).toEqual([-1, 0, -1]);
  expect(b.getAttribute("aria-checked")).toBe("true");
  expect(b.hasAttribute("aria-readonly")).toBe(false);
  markSelection(
    choices,
    ["A", "B"],
    selectionRules(interactionOf("2"), "multiple"),
    true,
  );
  expect(choices.map(([element]) => element.getAttribute("role"))).toEqual([
    "checkbox",
    "checkbox",
    "checkbox",
  ]);
  expect(choices.map(([element]) => element.tabIndex)).toEqual([0, 0, 0]);
  expect(c.getAttribute("aria-disabled")).toBe("true");
  expect(a.hasAttribute("aria-disabled")).toBe(false);
  expect(a.getAttribute("aria-readonly")).toBe("true");
});

test("among radio buttons the arrow keys move to the next or previous choice, wrapping round, and the space bar and Enter activate the one focused", () => {
  const rules = selectionRules(interactionOf(), "single");
  expect(keyedChoice(keydown("ArrowDown"), 2, 3, rules)).toBe(0);
  expect(keyedChoice(keydown("ArrowUp"), 0, 3, rules)).toBe(2);
  expect(keyedChoice(keydown("ArrowRight"), 1, 3, rules)).toBe(2);
  const space = keydown(" ");
  expect(keyedChoice(space, 1, 3, rules)).toBe(1);
  expect(space.defaultPrevented).toBe(true);
  const tab = keydown("Tab");
  expect(keyedChoice(tab, 1, 3, rules)).toBeUndefined();
  expect(tab.defaultPrevented).toBe(false);
});

test("among checkboxes the arrow keys activate nothing", () => {
  const rules = selectionRules(interactionOf("0"), "multiple");
  const arrow = keydown("ArrowDown");
  expect(keyedChoice(arrow, 0, 3, rules)).toBeUndefined();
  expect(arrow.defaultPrevented).toBe(false);
});

test("a key held down, or pressed with Ctrl, Alt, or Meta, activates nothing", () => {
  const several = { allowsMultiple: true, maxChoices: 0 };
  const one = { allowsMultiple: false, maxChoices: 1 };
  const place = (init: KeyboardEventInit, rules = several) =>
    keyedChoice(new KeyboardEvent("keydown", init), 0, 3, rules);
  expect(place({ key: " " })).toBe(0);
  expect(place({ key: " ", repeat: true })).toBeUndefined();
  expect(place({ key: "Enter", ctrlKey: true })).toBeUndefined();
  expect(place({ key: "ArrowLeft", altKey: true }, one)).toBeUndefined();
  expect(place({ key: "ArrowLeft", metaKey: true }, one)).toBeUndefined();
  // The page is not scrolled by a space bar that is held.
  const held = new KeyboardEvent("keydown", {
    key: " ",
    repeat: true,
    cancelable: true,
  });
  keyedChoice(held, 0, 3, several);
  expect(held.defaultPrevented).toBe(true);
});
