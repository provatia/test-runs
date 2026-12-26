import type { Move } from "@provatia/attempt-controller";
import { layoutFindings } from "@provatia/browser-testing/layout";
import type { AvailableMoves, ItemKey } from "@provatia/kernel-client";
import { expect, onTestFinished, test } from "vitest";
import { userEvent } from "vitest/browser";

import { movesWith } from "../../../samples/attempts.ts";
import {
  CheckAnswersEvent,
  NavigateEvent,
  type ProvatiaNavigation,
} from "../../../src/index.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import { placeInPage } from "../../placed-item.ts";
import { resizeViewport } from "../../viewport.ts";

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

/**
 * player/design-system#Early end on a phone
 * player/design-system#Title of a page on a phone
 */
test("on the narrowest screen, also with its text at twice the size, the place is whole and lies over no move, and a title and what stands beside an early end lie above the moves", async () => {
  await resizeViewport(320, 640);
  document.body.style.margin = "0";
  onTestFinished(() => document.body.removeAttribute("style"));
  const items = Array.from(
    { length: 100 },
    (_, index) => `I${String(index + 1)}` as ItemKey,
  );
  const places = {
    number: { numbers: { first: 100, last: 100 }, titles: {} },
    numbers: { numbers: { first: 91, last: 100 }, titles: {} },
    title: {
      numbers: undefined,
      titles: { I100: "Pertanggungjawaban: jawab dengan berbicara" },
    },
  };
  const linear = { items: [] };
  const moves = {
    "a middle question": { items },
    "the last question": { items, next: false },
    "a linear question": { ...linear, end_test: false },
    "an early end": linear,
    "the end": { ...linear, next_ends_test: true },
  };
  const found: string[] = [];
  for (const [locale, endTest] of [
    [ENGLISH, "End the examination"],
    [ENGLISH, "Finish and hand in the paper"],
    [INDONESIAN, "Akhiri ujian"],
    [INDONESIAN, "Mempertanggungjawabkan jawaban"],
  ] as const) {
    for (const [place, shown] of Object.entries(places)) {
      for (const [at, offered] of Object.entries(moves)) {
        for (const previous of [false, true]) {
          const progress = document.createElement("provatia-progress");
          const navigation = document.createElement("provatia-navigation");
          // The words of a host, as the candidate interface gives them.
          navigation.locale = {
            ...locale,
            strings: {
              ...locale.strings,
              navigation: { ...locale.strings.navigation, endTest },
            },
          };
          progress.locale = locale;
          Object.assign(progress, shown, {
            items: offered.items,
            lastNumber: 100,
            position: "I100",
          });
          navigation.moves = movesWith({ ...offered, previous });
          // The room that the player leaves at the edges of the screen.
          navigation.style.paddingInline = "20px";
          navigation.append(progress);
          document.body.append(navigation);
          await navigation.updateComplete;
          await progress.updateComplete;
          const isAbove = place === "title" || at === "an early end";
          for (const size of ["100%", "200%"]) {
            document.documentElement.style.fontSize = size;
            const tops = controls(navigation).map(
              (control) => control.getBoundingClientRect().top,
            );
            const { bottom } = progress.getBoundingClientRect();
            found.push(
              ...[
                ...layoutFindings(),
                ...(isAbove && bottom > Math.min(...tops)
                  ? ["it does not stand above the moves"]
                  : []),
              ].map(
                (finding) =>
                  `${place} at ${at}${previous ? " with a way back" : ""}, ${locale.language}, ${size}: ${finding}`,
              ),
            );
          }
          document.documentElement.style.fontSize = "";
          navigation.remove();
        }
      }
    }
  }
  expect(found).toEqual([]);
});

/** player/accessibility#Two keys at two controls */
test("a key at another control than the last pressed is taken, however soon, and a double click there once", async () => {
  const navigation = await placed({ previous: true });
  const question = document.createElement("section");
  question.tabIndex = -1;
  placeInPage(question);
  const moves: string[] = [];
  navigation.addEventListener(NavigateEvent.type, ({ move }) => {
    moves.push(move.move);
    // As the player does once it shows the question moved to.
    queueMicrotask(() => question.focus());
  });
  const [back, next] = controls(navigation);
  for (const control of [next, back, next]) {
    control?.focus();
    await userEvent.keyboard(" ");
  }
  expect(moves).toEqual(["next", "previous", "next"]);
  await userEvent.dblClick(next ?? navigation);
  expect(moves.slice(3)).toEqual(["next"]);
});

/** player/accessibility#Two keys at one control, with others between */
test("a key at the control pressed last is taken after a Tab, however soon", async () => {
  const navigation = await placed({});
  const question = document.createElement("section");
  question.tabIndex = -1;
  navigation.before(question);
  onTestFinished(() => question.remove());
  const moves: string[] = [];
  navigation.addEventListener(NavigateEvent.type, ({ move }) => {
    moves.push(move.move);
    // As the player does once it shows the question moved to.
    queueMicrotask(() => question.focus());
  });
  controls(navigation)[0]?.focus();
  await userEvent.keyboard("{Enter}{Tab}{Enter}");
  expect(moves).toEqual(["next", "next"]);
});
