import type { RemainingTime } from "@provatia/kernel-client";
import { expect, test } from "vitest";

import { type ProvatiaTimers } from "../../../src/index.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import { placeInPage } from "../../placed-item.ts";

/** The time left in the test. */
function ofTest(seconds: number): RemainingTime {
  return { unit: "test", identifier: "planets", title: "The planets", seconds };
}

/** The time left in the section `S1`, "Warm-up". */
function ofWarmUp(seconds: number): RemainingTime {
  return { unit: "section", identifier: "S1", title: "Warm-up", seconds };
}

/** Timers that show `timers` and the time until the delivery's end. */
async function placed(
  timers: readonly RemainingTime[],
  deliveryEnd?: number,
): Promise<ProvatiaTimers> {
  const element = document.createElement("provatia-timers");
  element.timers = timers;
  element.deliveryEnd = deliveryEnd;
  element.warningMinutes = 5;
  placeInPage(element);
  await element.updateComplete;
  return element;
}

/** What `element` shows, in words. */
function shown(element: ProvatiaTimers): string | undefined {
  return element.shadowRoot
    ?.querySelector("button")
    ?.innerText.replace(/\s+/g, " ")
    .trim();
}

/** The times `element` highlights. */
function highlighted(element: ProvatiaTimers): string[] {
  return [...(element.shadowRoot?.querySelectorAll("mark") ?? [])].map((mark) =>
    mark.textContent.trim(),
  );
}

/**
 * player/shell#Remaining time shown
 * player/shell#Timer named by its unit's title
 */
test("the time left in a section stands beside its title", async () => {
  expect(shown(await placed([ofWarmUp(600)]))).toBe("Warm-up 10:00");
});

test("the time left in the test stands alone, in minutes and seconds, from an hour on in hours too, rounded up to the second", async () => {
  for (const [seconds, time] of [
    [4500, "1:15:00"],
    [3599.2, "1:00:00"],
    [601, "10:01"],
    [0.4, "00:01"],
    [0, "00:00"],
  ] as const) {
    expect(shown(await placed([ofTest(seconds)]))).toBe(time);
  }
});

test("the times of the parts that end before what holds them come before that of the whole test, and the others are left out", async () => {
  const item: RemainingTime = { unit: "item", identifier: "I1", seconds: 90 };
  expect(shown(await placed([ofTest(4500), ofWarmUp(600), item]))).toBe(
    "I1 01:30 Warm-up 10:00 In all 1:15:00",
  );
  expect(shown(await placed([ofTest(500), ofWarmUp(600)]))).toBe("08:20");
});

/**
 * player/shell#Time until the delivery's end shown
 * player/shell#Test's time ends before the delivery's end
 */
test("of the test's time and the delivery's end, the one that ends the attempt is shown", async () => {
  expect(shown(await placed([ofTest(2400)], 1200))).toBe("20:00");
  expect(shown(await placed([ofTest(120)], 300))).toBe("02:00");
  expect(shown(await placed([], 1200))).toBe("20:00");
});

/** player/shell#Times hidden */
test("a press hides the time and another shows it, and it comes back by itself, highlighted, with 5 minutes left, until it is hidden again", async () => {
  const element = await placed([ofTest(302)]);
  const button = element.shadowRoot?.querySelector("button");
  expect(button?.getAttribute("aria-label")).toBe("Time left: 05:02");
  expect(button?.title).toBe("Hide the time");
  expect(highlighted(element)).toEqual([]);
  button?.click();
  await element.updateComplete;
  expect(shown(element)).toBe("Show the time");
  element.timers = [ofTest(301)];
  await element.updateComplete;
  expect(shown(element)).toBe("Show the time");
  element.timers = [ofTest(300)];
  await element.updateComplete;
  expect(shown(element)).toBe("05:00");
  expect(highlighted(element)).toEqual(["05:00"]);
  button?.click();
  element.timers = [ofTest(299)];
  await element.updateComplete;
  expect(shown(element)).toBe("Show the time");
});

/** player/shell#Times hidden until the minute the delivery states */
test("where the kernel gives 1 warning minute, hidden time comes back by itself, highlighted, only with 1 minute left", async () => {
  const element = await placed([ofTest(301)]);
  element.warningMinutes = 1;
  element.shadowRoot?.querySelector("button")?.click();
  await element.updateComplete;
  element.timers = [ofTest(300)];
  await element.updateComplete;
  expect(shown(element)).toBe("Show the time");
  element.timers = [ofTest(60)];
  await element.updateComplete;
  expect([shown(element), highlighted(element)]).toEqual(["01:00", ["01:00"]]);
});

test("a time hidden within its warning comes back with the next part, which begins within it", async () => {
  const element = await placed([ofTest(3600), ofWarmUp(120)]);
  element.shadowRoot?.querySelector("button")?.click();
  await element.updateComplete;
  expect(shown(element)).toBe("Show the time");
  element.timers = [
    ofTest(3590),
    { unit: "section", identifier: "S2", title: "Warm-up", seconds: 60 },
  ];
  await element.updateComplete;
  expect(shown(element)).toBe("Warm-up 01:00 In all 59:50");
});

test("the timers show nothing while no time limit is active", async () => {
  const element = await placed([]);
  expect(element.shadowRoot?.querySelector("button")).toBeNull();
});

test("the timers write the time and their words as the locale does", async () => {
  const element = await placed([ofTest(4500), ofWarmUp(600)]);
  element.locale = INDONESIAN;
  await element.updateComplete;
  expect(shown(element)).toBe("Warm-up 10.00 Seluruhnya 1.15.00");
  const button = element.shadowRoot?.querySelector("button");
  expect(button?.getAttribute("lang")).toBe("id");
});
