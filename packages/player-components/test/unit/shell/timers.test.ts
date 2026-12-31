import { layoutFindings } from "@provatia/browser-testing/layout";
import type { RemainingTime } from "@provatia/kernel-client";
import "@provatia/tokens/tokens.css";
import { expect, onTestFinished, test } from "vitest";

import { deliveryEndAhead, type ProvatiaTimers } from "../../../src/index.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import { linesOf, placeInPage } from "../../placed-item.ts";
import { resizeViewport } from "../../viewport.ts";

/** The time left in the test. */
function ofTest(seconds: number): RemainingTime {
  return {
    unit: "test",
    identifier: "planets",
    title: "The planets",
    seconds,
    running: true,
  };
}

/** The time left in the section `S1`, "Warm-up". */
function ofWarmUp(seconds: number): RemainingTime {
  return {
    unit: "section",
    identifier: "S1",
    title: "Warm-up",
    seconds,
    running: true,
  };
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

/** player/design-system#Word wider than the screen */
test("beside what is saved, on a phone with text at 200%, a section's title breaks where it must, and no other word does", async () => {
  await resizeViewport(320, 640);
  const { style } = document.documentElement;
  onTestFinished(() => {
    style.fontSize = "";
  });
  style.fontSize = "200%";
  // As the bar of the player holds them.
  const bar = document.createElement("div");
  bar.setAttribute(
    "style",
    "display: flex; justify-content: space-between; gap: 16px; width: 280px",
  );
  const saved = document.createElement("provatia-save-indicator");
  saved.locale = INDONESIAN;
  saved.state = "saved";
  const timers = await placed([
    { ...ofWarmUp(600), title: "Mempertanggungjawabkan pilihan" },
  ]);
  bar.append(saved, timers);
  placeInPage(bar);
  await saved.updateComplete;
  expect(layoutFindings()).toEqual([]);
  expect(linesOf(saved, "Tersimpan")).toBe(1);
  expect(linesOf(timers, "10:00")).toBe(1);
});

/**
 * player/shell#Remaining time shown
 * player/shell#Timer named by its unit's title
 */
test("the time left in a section stands beside its title", async () => {
  expect(shown(await placed([ofWarmUp(600)]))).toBe("Warm-up 10:00");
});

/** player/shell#Timer of a test part without a title */
test("the time left in a test part without a title stands beside its number", async () => {
  const element = await placed([
    ofTest(1200),
    {
      unit: "test_part",
      identifier: "TP2",
      number: 2,
      seconds: 600,
      running: true,
    },
  ]);
  expect(shown(element)).toContain("Part 2 10:00");
});

test("the time left at a question stands beside its number, or its title where it stands for none", async () => {
  const element = await placed([
    {
      unit: "item",
      identifier: "I36",
      title: "Answer: Mars",
      seconds: 45,
      running: true,
    },
  ]);
  element.place = { first: 36, last: 36 };
  await element.updateComplete;
  expect(shown(element)).toBe("Question 36 00:45");
  element.place = "Petunjuk";
  await element.updateComplete;
  expect(shown(element)).toBe("Petunjuk 00:45");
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
  const item: RemainingTime = {
    unit: "item",
    identifier: "I1",
    seconds: 90,
    running: true,
  };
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

/**
 * player/shell#Delivery's end after the time of every test part
 * player/shell#Delivery's end before the last test part can end
 * player/shell#Test without a time limit days before the delivery's end
 */
test("the time until the delivery's end is shown in its last day, where it comes before the attempt's own limits", async () => {
  const reading: RemainingTime = {
    unit: "test_part",
    identifier: "P1",
    title: "Reading",
    seconds: 600,
    running: true,
  };
  const beside = async (
    timers: readonly RemainingTime[],
    untilDeliveryEnd: number,
    deliveryEndComesFirst: boolean,
  ) => {
    const end = deliveryEndAhead({ untilDeliveryEnd, deliveryEndComesFirst });
    return shown(await placed(timers, end));
  };
  expect(await beside([reading], 36_000, false)).toBe("Reading 10:00");
  expect(await beside([reading], 1200, true)).toBe(
    "Reading 10:00 In all 20:00",
  );
  expect(await beside([], 259_200, true)).toBeUndefined();
  expect(await beside([], 18_000, true)).toBe("5:00:00");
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
    {
      unit: "section",
      identifier: "S2",
      title: "Warm-up",
      seconds: 60,
      running: true,
    },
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
