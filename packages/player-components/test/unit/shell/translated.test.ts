import type { ItemKey } from "@provatia/kernel-client";
import type { LitElement } from "lit";
import { expect, test } from "vitest";

import "../../../src/index.ts";
import "../../../src/shell/breaks.ts";
import "../../../src/shell/part-schedule.ts";
import { placeInPage } from "../../placed-item.ts";

/**
 * Puts each text of `element` into elements of its own, as the translation of
 * a browser does.
 */
function translate({ renderRoot }: LitElement): void {
  const walker = document.createTreeWalker(renderRoot, NodeFilter.SHOW_TEXT);
  const texts: Text[] = [];
  while (walker.nextNode()) {
    texts.push(walker.currentNode as Text);
  }
  for (const text of texts.filter(({ data }) => data.trim() !== "")) {
    const translated = document.createElement("span");
    translated.append(text.data);
    text.replaceWith(translated);
  }
}

/** The text `element` shows, each run of white space read as one space. */
function textOf({ renderRoot }: LitElement): string {
  return renderRoot.textContent.replaceAll(/\s+/g, " ").trim();
}

/**
 * What `element` shows once `change` changed it in a page that the browser
 * had translated.
 */
async function changedOnceTranslated(
  element: LitElement,
  change: () => void,
): Promise<string> {
  placeInPage(element);
  await element.updateComplete;
  translate(element);
  change();
  await element.updateComplete;
  return textOf(element);
}

/** player/shell#Page translated by the browser */
test("the time left goes on in a page that the browser translated, within the warning minutes too", async () => {
  for (const [before, after, told] of [
    [600, 599, "09:59"],
    [60, 59, "00:59"],
  ] as const) {
    const timers = document.createElement("provatia-timers");
    timers.warningMinutes = 5;
    timers.deliveryEnd = before;
    expect(
      await changedOnceTranslated(timers, () => {
        timers.deliveryEnd = after;
      }),
    ).toBe(told);
  }
});

/** player/shell#Page translated by the browser */
test("the place in the test, the counts, and the save state are those of now in a page that the browser translated", async () => {
  const items = ["I1", "I2"] as ItemKey[];
  const progress = document.createElement("provatia-progress");
  progress.items = items;
  progress.lastNumber = 2;
  progress.numbers = { first: 1, last: 1 };
  progress.position = items[0];
  const told = await changedOnceTranslated(progress, () => {
    progress.answered = items.slice(0, 1);
    progress.numbers = { first: 2, last: 2 };
    progress.position = items[1];
  });
  expect(told).toContain("2 of 2 1 answered, 1 not");

  const indicator = document.createElement("provatia-save-indicator");
  indicator.state = "saving";
  expect(
    await changedOnceTranslated(indicator, () => {
      indicator.state = "saved";
    }),
  ).toBe("Saved");
});

/** player/shell#Page translated by the browser */
test("the time of a break and the time until a part opens go on in a page that the browser translated", async () => {
  const pause = document.createElement("provatia-break");
  const during = (secondsLeft: number): typeof pause.snapshot => ({
    breaks: { state: "running", secondsLeft },
    isConnected: true,
    timers: [],
    untilDeliveryEnd: undefined,
    deliveryEndComesFirst: false,
  });
  pause.snapshot = during(300);
  expect(
    await changedOnceTranslated(pause, () => {
      pause.snapshot = during(299);
    }),
  ).toContain("04:59");

  const schedule = document.createElement("provatia-part-schedule");
  const before = (untilOpening: number): typeof schedule.snapshot => ({
    positionChange: "moved",
    status: {
      awaiting_test_part: {
        identifier: "english",
        number: 2,
        title: "Bahasa Inggris",
        opens_at: "2026-12-19T02:25:00Z",
      },
    },
    untilOpening,
  });
  schedule.snapshot = before(900);
  expect(
    await changedOnceTranslated(schedule, () => {
      schedule.snapshot = before(899);
    }),
  ).toContain("14:59");
});
