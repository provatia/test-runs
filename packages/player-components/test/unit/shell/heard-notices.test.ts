/**
 * What the notices say where the status that shows them does not reach: beneath
 * an open dialog, to a candidate who writes on at a pause, and once a recording
 * is over that they came over.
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

/**
 * A page as the player's, which holds the notices, of an attempt that is as
 * `first` at first, and `beside`.
 */
async function placePage(
  beside: readonly Element[],
  first: Partial<Snapshot> = {},
) {
  const page = document.createElement("div");
  const root = page.attachShadow({ mode: "open" });
  const notices = document.createElement("provatia-notices");
  notices.snapshot = snapshotAt("I1", first);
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

/**
 * An audio of the page, and an interaction that records the candidate, each
 * with what starts and ends its sound.
 */
function sounds() {
  const audio = document.createElement("audio");
  let isPlaying = false;
  let isStuck = false;
  Object.defineProperties(audio, {
    paused: { get: () => !isPlaying },
    readyState: {
      get: () =>
        isStuck
          ? HTMLMediaElement.HAVE_CURRENT_DATA
          : HTMLMediaElement.HAVE_ENOUGH_DATA,
    },
  });
  const recorder = Object.assign(document.createElement("div"), {
    needsSilence: false,
  });
  return {
    "a recording plays": {
      element: audio,
      sound: (isOn: boolean) => {
        isPlaying = isOn;
      },
      stick: () => {
        isStuck = true;
      },
    },
    "an answer is recorded": {
      element: recorder,
      sound: (isOn: boolean) => {
        recorder.needsSilence = isOn;
      },
    },
  };
}

const left = (seconds: number) =>
  ({
    unit: "test",
    identifier: "T1",
    number: 1,
    seconds,
    running: true,
  }) as const;

/** The live region that shows the notices of `notices`. */
const statusOf = (notices: HTMLElement) =>
  notices.shadowRoot?.querySelector('[part="notices"]');

/**
 * player/shell#Time warning over a recording that plays once
 * player/shell#More time during a spoken answer
 */
test.for(["a recording plays", "an answer is recorded"] as const)(
  "what the notices begin to say while %s is shown at once, and said once it is over",
  async (what) => {
    const { element, sound } = sounds()[what];
    const { notices, show } = await placePage([element], {
      timers: [left(181)],
      timeWarningMinutes: 3,
    });
    const heard = listenTo(notices.renderRoot);
    sound(true);

    await pass(1_000);
    await show({ timers: [left(180)], timeWarningMinutes: 3 });
    const shown = statusOf(notices);
    expect(shown?.textContent.trim()).toBe(STRINGS.timeLeft("3 minutes"));
    expect(shown?.ariaLive).toBe("off");
    await pass(5_000);
    await show({ timers: [left(475)], timeWarningMinutes: 3 });
    await pass(5_000);
    expect(heard).toEqual([]);

    sound(false);
    await pass(400);
    expect(heard).toEqual([]);
    await pass(1_000);
    const moreTime = `${STRINGS.moreTime} ${STRINGS.timeLeft("7 minutes, 55 seconds")}`;
    expect(heard).toEqual([moreTime]);
    // What comes while the notice is still shown is heard as well, and what
    // comes once none is, from the status that shows it.
    await show({ timers: [left(468)], ...PAUSED });
    await pass(SPOKEN_MILLISECONDS);
    expect(heard).toEqual([moreTime, STRINGS.suspended]);
    await show({ timers: [left(468)] });
    await pass(68_000);
    await show({ timers: [left(400)] });
    expect(shown?.textContent.trim()).toBe("");
    expect(shown?.ariaLive).toBe(null);
  },
);

/** player/shell#Warning that has gone by the end of a recording */
test("of a time warned of whose notice has gone by the end of a recording, what is left then is said", async () => {
  const { element, sound } = sounds()["a recording plays"];
  const { notices, show } = await placePage([element], {
    timers: [left(301)],
  });
  const heard = listenTo(notices.renderRoot);
  sound(true);
  for (let seconds = 300; seconds >= 180; seconds -= 30) {
    await pass(seconds === 300 ? 1_000 : 30_000);
    await show({ timers: [left(seconds)] });
  }
  expect(statusOf(notices)?.textContent.trim()).toBe("");
  expect(statusOf(notices)?.ariaLive).toBe("off");

  sound(false);
  await pass(1_500);
  expect(heard).toEqual([STRINGS.timeLeft("3 minutes")]);
  await show({ timers: [left(179)] });
  expect(statusOf(notices)?.ariaLive).toBe(null);
});

test("what comes between two recordings that follow each other at once waits for the second", async () => {
  const { element, sound } = sounds()["a recording plays"];
  const { notices, show } = await placePage([element], {
    timers: [left(301)],
  });
  const heard = listenTo(notices.renderRoot);
  sound(true);
  await pass(1_000);
  await show({ timers: [left(300)] });
  await pass(400);
  sound(false);
  await pass(300);
  sound(true);
  await pass(3_000);
  expect(heard).toEqual([]);
  sound(false);
  await pass(1_500);
  expect(heard).toEqual([STRINGS.timeLeft("5 minutes")]);
});

/** player/shell#Time warning over a recording that plays once */
test("what comes over a recording while a dialog is open is said from within the dialog once the recording is over", async () => {
  const component = display();
  const { element, sound } = sounds()["a recording plays"];
  const { root, show } = await placePage([component, element], {
    timers: [left(301)],
  });
  const dialog = () => component.shadowRoot?.querySelector("dialog");
  await vi.waitFor(() => {
    expect(dialog()).toBeTruthy();
  });
  dialog()?.showModal();
  const beneath = listenTo(root);
  const within = listenTo(dialog() as Node);
  sound(true);
  await pass(1_000);
  await show({ timers: [left(300)] });
  await pass(3_000);
  expect(within).toEqual([]);

  sound(false);
  await pass(1_500);
  expect(within).toEqual([STRINGS.timeLeft("5 minutes")]);
  expect(beneath).toEqual([]);
});

/** player/shell#Recording that stands still without a connection */
test("that the connection is lost is said where the recording lacks its next part", async () => {
  const { element, sound, stick } = sounds()["a recording plays"];
  const { notices, show } = await placePage([element]);
  sound(true);
  await show({ isConnected: false });
  stick();
  await pass(3_000);
  await notices.updateComplete;
  const status = statusOf(notices);
  expect(status?.textContent.trim()).toBe(STRINGS.offline);
  expect(status?.ariaLive).toBe(null);
});

test("a recording that repeats itself without end holds nothing back", async () => {
  const { element, sound } = sounds()["a recording plays"];
  const { notices, show } = await placePage([element]);
  element.loop = true;
  sound(true);
  await show(PAUSED);
  expect(statusOf(notices)?.textContent.trim()).toBe(STRINGS.suspended);
  expect(statusOf(notices)?.ariaLive).toBe(null);
});

/** player/shell#Answer saved while a recording plays */
test("the save state changes over a recording without being said", async () => {
  const { element, sound } = sounds()["a recording plays"];
  const indicator = document.createElement("provatia-save-indicator");
  await placePage([element, indicator]);
  const status = indicator.shadowRoot?.querySelector("[role=status]");
  sound(true);
  for (const state of ["saving", "saved"] as const) {
    indicator.state = state;
    await indicator.updateComplete;
    expect(status?.textContent).toBe(ENGLISH.strings.save[state]);
    expect(status?.ariaLive).toBe("off");
  }

  sound(false);
  for (const state of ["saving", "saved"] as const) {
    indicator.state = state;
    await indicator.updateComplete;
  }
  expect(status?.ariaLive).toBe(null);
});
