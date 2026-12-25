import type { Move } from "@provatia/attempt-controller";
import type { AvailableMoves } from "@provatia/kernel-client";
import { expect, test } from "vitest";

import { movesWith } from "../../../samples/attempts.ts";
import {
  CheckAnswersEvent,
  NavigateEvent,
  type ProvatiaNavigation,
} from "../../../src/index.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import { placeInPage } from "../../placed-item.ts";

/** A navigation that shows the moves `changed` names. */
async function placed(
  changed: Partial<AvailableMoves>,
): Promise<ProvatiaNavigation> {
  const navigation = document.createElement("provatia-navigation");
  navigation.moves = movesWith(changed);
  placeInPage(navigation);
  await navigation.updateComplete;
  return navigation;
}

/** The controls `navigation` shows. */
function controls(navigation: HTMLElement): HTMLButtonElement[] {
  return [...(navigation.shadowRoot?.querySelectorAll("button") ?? [])];
}

/** Their labels. */
function labels(navigation: HTMLElement): string[] {
  return controls(navigation).map((button) => button.textContent.trim());
}

/** player/shell#Linear part */
test("the navigation offers only the moves the kernel reports, and the end where no question follows", async () => {
  const linear = { items: [], previous: false };
  for (const [moves, shown] of [
    [{ end_test: false }, ["Next"]],
    [{ previous: true }, ["Back", "Next"]],
    [{ previous: true, next: false }, ["Back", "Review"]],
    [{ next: false, end_test: false, end_test_part: true }, ["Review"]],
    // The end held back for a minimum time, which the kernel's refusal states.
    [{ next: false, end_test: false }, ["Review"]],
    [linear, ["End the test", "Next"]],
    [{ ...linear, end_test: false }, ["Next"]],
    // Held back until the question is answered.
    [{ ...linear, next: false }, ["End the test", "Next"]],
    [{ ...linear, next_ends_test: true }, ["End the test"]],
    [{ ...linear, next: false, next_ends_test: true }, ["End the test"]],
  ] as const) {
    expect(labels(await placed(moves)), JSON.stringify(moves)).toEqual(shown);
  }
});

/** player/shell#Last question closed by its time */
test("the last question of a linear test offers the end where the kernel held it back when it was shown", async () => {
  const navigation = await placed({
    items: [],
    previous: false,
    next: false,
    end_test: false,
    next_ends_test: true,
  });
  expect(labels(navigation)).toEqual(["End the test"]);
});

test("the navigation reports the move the candidate asks for, and never an end but the page before it", async () => {
  const asked: (Move | "check")[] = [];
  for (const moves of [
    { previous: true },
    { items: [] },
    { items: [], next_ends_test: true },
  ]) {
    const navigation = await placed(moves);
    navigation.addEventListener(NavigateEvent.type, ({ move }) =>
      asked.push(move),
    );
    navigation.addEventListener(CheckAnswersEvent.type, () =>
      asked.push("check"),
    );
    for (const button of controls(navigation)) {
      button.click();
    }
  }
  expect(asked).toEqual([
    { move: "previous" },
    { move: "next" },
    "check",
    { move: "next" },
    "check",
  ]);
});

test("no move can be asked for while one is in progress, and the control activated keeps the focus", async () => {
  const navigation = await placed({ previous: true });
  const buttons = controls(navigation);
  const next =
    navigation.shadowRoot?.querySelector<HTMLElement>('[part="next"]');
  next?.focus();
  navigation.busy = true;
  await navigation.updateComplete;
  expect(buttons.map((button) => button.getAttribute("aria-disabled"))).toEqual(
    ["true", "true"],
  );
  expect(navigation.shadowRoot?.activeElement).toBe(next);
  const asked: Event[] = [];
  navigation.addEventListener(NavigateEvent.type, (event) => asked.push(event));
  for (const button of buttons) {
    button.click();
  }
  expect(asked).toEqual([]);
});

test("the way back keeps its name on a screen too narrow for its word", async () => {
  const navigation = await placed({ previous: true });
  navigation.setAttribute("style", "width: 280px");
  const [back] = controls(navigation);
  expect(back?.innerText.trim()).toBe("");
  expect(back?.getAttribute("aria-label")).toBe("Back");
});

test("the navigation shows the strings of the locale it is given, marked with its language", async () => {
  const navigation = await placed({ previous: true });
  const region = navigation.shadowRoot?.querySelector("nav");
  expect(region?.getAttribute("lang")).toBe(ENGLISH.language);
  navigation.locale = INDONESIAN;
  await navigation.updateComplete;
  const strings = INDONESIAN.strings.navigation;
  expect(region?.getAttribute("lang")).toBe(INDONESIAN.language);
  expect(region?.getAttribute("aria-label")).toBe(strings.label);
  expect(labels(navigation)).toEqual([strings.previous, strings.next]);
});
