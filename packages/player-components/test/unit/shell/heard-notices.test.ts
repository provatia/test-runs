/**
 * What the notices say where the status that shows them does not reach: beneath
 * an open dialog, and to a candidate who writes on at a pause.
 */
import type { Snapshot } from "@provatia/attempt-controller";
import { beforeEach, expect, onTestFinished, test, vi } from "vitest";

import { inEnglish } from "../../../gallery/support.ts";
import { snapshotAt } from "../../../samples/attempts.ts";
import { itemMarkup } from "../../../samples/items.ts";
import { DisplayOffer } from "../../../src/accessibility/display-offer.ts";
import { initialSupports } from "../../../src/accessibility/active-supports.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import "../../../src/shell/display.ts";
import "../../../src/shell/later-components.ts";
import { placeInPage } from "../../placed-item.ts";

const STRINGS = ENGLISH.strings.notices;
const PAUSED = { state: "suspended" } as const;

/** Longer than a status is empty before its words come. */
const SPOKEN_MILLISECONDS = 200;

beforeEach(() => {
  vi.useFakeTimers({
    toFake: ["setTimeout", "clearTimeout", "performance"],
  });
  onTestFinished(() => {
    vi.useRealTimers();
  });
});

/** A page as the player's, which holds the notices and `beside`. */
async function placePage(beside: readonly Element[]) {
  const page = document.createElement("div");
  const root = page.attachShadow({ mode: "open" });
  const notices = document.createElement("provatia-notices");
  notices.snapshot = snapshotAt("I1");
  for (const element of [...beside, notices]) {
    inEnglish(element);
    root.append(element);
  }
  placeInPage(page);
  await notices.updateComplete;
  const show = async (snapshot: Partial<Snapshot>) => {
    notices.snapshot = snapshotAt("I1", snapshot);
    await notices.updateComplete;
  };
  return { root, notices, show };
}

/** Notes each paragraph that comes into `place`, a status that nobody sees. */
function listenTo(place: Node): string[] {
  const heard: string[] = [];
  const observer = new MutationObserver((records) => {
    for (const { target, addedNodes } of records) {
      for (const added of addedNodes) {
        // The status has a shadow root of its own, empty of words at first.
        if (
          added instanceof HTMLElement &&
          added.shadowRoot?.querySelector("[role=status]:not([part])")
        ) {
          observer.observe(added.shadowRoot, {
            childList: true,
            subtree: true,
          });
        }
      }
      // The status that shows the notices is a part of theirs.
      if (
        target instanceof Element &&
        target.matches("[role=status]:not([part])")
      ) {
        heard.push(
          ...Array.from(addedNodes, ({ textContent }) => textContent ?? ""),
        );
      }
    }
  });
  observer.observe(place, { childList: true, subtree: true });
  onTestFinished(() => observer.disconnect());
  return heard;
}

/** Has the clock reach `milliseconds` from now, and what is told be noted. */
async function pass(milliseconds: number) {
  await vi.advanceTimersByTimeAsync(milliseconds);
}

const feedback = () => {
  const component = document.createElement("provatia-modal-feedback");
  component.base = "https://kernel.example";
  component.markup = itemMarkup(
    "<p>Question 1</p>",
    "",
    '<qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="hint"><qti-content-body><p>Mars</p></qti-content-body></qti-modal-feedback>',
  );
  return component;
};

const display = () => {
  const component = document.createElement("provatia-display");
  const supports = { active: [], offered: ["text-appearance"], prohibited: [] };
  component.offer = new DisplayOffer(
    supports,
    initialSupports(supports, undefined).document,
  );
  return component;
};

/** player/shell#Pause while a dialog is open */
test.for([
  ["the feedback", feedback],
  ["the display settings", display],
] as const)(
  "what the notices say while the dialog of %s is open is said from within it, once",
  async ([, place]) => {
    const component = place();
    const { root, show } = await placePage([component]);
    const dialog = () => component.shadowRoot?.querySelector("dialog");
    await vi.waitFor(() => {
      expect(dialog()).toBeTruthy();
    });
    if (dialog()?.open === false) {
      dialog()?.showModal();
    }
    const beneath = listenTo(root);
    const within = listenTo(dialog() as Node);

    await show(PAUSED);
    await pass(SPOKEN_MILLISECONDS);
    expect(within).toEqual([STRINGS.suspended]);
    // The words shown again with each second that passes are not new.
    await show(PAUSED);
    await pass(20_000);
    expect(within).toEqual([STRINGS.suspended]);
    // Whoever reads through the dialog later finds nothing of it.
    expect(dialog()?.textContent).not.toContain(STRINGS.suspended);

    dialog()?.close();
    await pass(20_000);
    expect(beneath).toEqual([]);
    await show({});
    await pass(SPOKEN_MILLISECONDS);
    expect(within).toEqual([STRINGS.suspended]);
  },
);

/** A field and a button that a pause has closed, and a link, which it leaves. */
function closedControls() {
  const field = document.createElement("textarea");
  field.readOnly = true;
  const button = document.createElement("button");
  button.setAttribute("aria-disabled", "true");
  const link = document.createElement("a");
  link.href = "#help";
  return { field, button, link };
}

const press = (element: Element, key: string, modifiers = {}) =>
  element.dispatchEvent(
    new KeyboardEvent("keydown", {
      key,
      bubbles: true,
      composed: true,
      ...modifiers,
    }),
  );

/** player/shell#Candidate who types on at a pause */
test("a pause is said again once whoever types on, or presses what it closed, has stopped, and not for some seconds more", async () => {
  const { field, button, link } = closedControls();
  const { notices, show } = await placePage([field, button, link]);
  const heard = listenTo(notices.renderRoot);
  await show(PAUSED);
  for (let key = 0; key < 10; key += 1) {
    press(field, "a");
    await pass(300);
  }
  expect(heard).toEqual([]);
  await pass(1_000);
  expect(heard).toEqual([STRINGS.suspended]);

  button.click();
  await pass(5_000);
  expect(heard).toHaveLength(1);
  await pass(4_000);
  expect(heard).toEqual([STRINGS.suspended, STRINGS.suspended]);
  await pass(60_000);
  expect(heard).toHaveLength(2);
});

/** player/shell#Candidate who types on at a pause */
test("nothing is said again for a key that writes nothing, for a control that is open, or without a pause", async () => {
  const { field, button, link } = closedControls();
  const { notices, show } = await placePage([field, button, link]);
  const heard = listenTo(notices.renderRoot);
  press(field, "a");
  button.click();
  await pass(5_000);
  await show(PAUSED);
  press(field, "Tab");
  press(field, "ArrowDown");
  press(field, "c", { ctrlKey: true });
  link.click();
  await pass(5_000);
  expect(heard).toEqual([]);
  // The pause may be over before it is said.
  press(field, "a");
  await show({});
  await pass(5_000);
  expect(heard).toEqual([]);
});
