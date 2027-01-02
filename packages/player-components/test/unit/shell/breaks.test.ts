import type { Breaks } from "@provatia/attempt-controller";
import { pressEnterAt } from "@provatia/browser-testing/keys";
import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { snapshotAt } from "../../../samples/attempts.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import type { Locale } from "../../../src/locales/locale.ts";
import type {
  BreakSnapshot,
  ProvatiaBreak,
  ProvatiaBreakControl,
} from "../../../src/shell/breaks.ts";
import "../../../src/shell/breaks.ts";
import { partOf, placeInPage } from "../../placed-item.ts";

afterEach(() => {
  vi.useRealTimers();
});

/** A candidate on no break, with ten minutes of breaks left. */
const TEN_MINUTES: Breaks = { state: "none", secondsLeft: 600 };

/** The same candidate, who asks for one. */
const ASKED_FOR: Breaks = { ...TEN_MINUTES, state: "asked_for" };

/** The control of `breaks`, its button, and what it asks for, in order. */
async function placeControl(breaks: Breaks | undefined) {
  const control = document.createElement("provatia-break-control");
  control.snapshot = snapshotAt("I1", { breaks });
  placeInPage(control);
  await control.updateComplete;
  const asked: boolean[] = [];
  control.addEventListener("provatia-take-break", ({ isWanted }) => {
    asked.push(isWanted);
  });
  return { control, asked };
}

/** The button of `control` that takes a break. */
function button(control: ProvatiaBreakControl): HTMLElement {
  return partOf(control, '[part="break"]', "control for a break");
}

/** What the button of `control` says, and whether it does anything. */
function offered(control: ProvatiaBreakControl): [string, boolean] {
  const shown = button(control);
  return [
    shown.textContent.trim(),
    shown.getAttribute("aria-disabled") !== "true",
  ];
}

test("a candidate without breaks is shown no control", async () => {
  const { control } = await placeControl(undefined);
  expect(control.shadowRoot?.querySelector("button")).toBeNull();
});

test("the control asks for a break by the keyboard, and does nothing until the break asked for has taken a second, after which it says that the time runs, and cancels it", async () => {
  vi.useFakeTimers();
  const { control, asked } = await placeControl(TEN_MINUTES);
  expect(offered(control)).toEqual(["Take a break", true]);
  control.focus();
  await userEvent.keyboard("{Enter}");
  expect(asked).toEqual([true]);

  control.snapshot = snapshotAt("I1", { breaks: ASKED_FOR });
  await control.updateComplete;
  button(control).click();
  expect(asked).toEqual([true]);
  expect(offered(control)).toEqual(["Take a break", false]);
  const status = partOf(control, '[role="status"]', "status");
  const told = () => status.textContent.trim();
  expect(told()).toBe("");
  // A second's count of the break left goes on with the wait.
  control.snapshot = snapshotAt("I1", { breaks: ASKED_FOR });
  await vi.advanceTimersByTimeAsync(1_000);
  await control.updateComplete;
  expect(offered(control)).toEqual(["Cancel the break", true]);
  expect(told()).toBe(
    "Your break has not started yet. Until it does, the time runs.",
  );
  button(control).click();
  expect(asked).toEqual([true, false]);

  control.snapshot = snapshotAt("I1", { breaks: TEN_MINUTES });
  await control.updateComplete;
  expect(offered(control)).toEqual(["Take a break", true]);
  expect(told()).toBe("");
});

test("a break asked for can be taken back after its second also where the control has moved in the page meanwhile, as in the player's bar as the screen narrows", async () => {
  vi.useFakeTimers();
  const { control } = await placeControl({
    state: "asked_for",
    secondsLeft: 9,
  });
  document.body.append(control);
  await vi.advanceTimersByTimeAsync(1_000);
  await control.updateComplete;
  expect(offered(control)).toEqual(["Cancel the break", true]);
});

/** player/shell#Break asked for that a pause came before */
test.each([
  {
    until: "asks again",
    goOn: (control: ProvatiaBreakControl) => {
      control.snapshot = snapshotAt("I1", { breaks: ASKED_FOR });
    },
  },
  {
    until: "leaves the question",
    goOn: (control: ProvatiaBreakControl) => {
      control.snapshot = snapshotAt("I2", { breaks: TEN_MINUTES });
    },
  },
])(
  "that a break asked for did not start for a pause is said until the candidate $until, and nothing of one that they cancelled",
  async ({ goOn }) => {
    const { control } = await placeControl({
      ...TEN_MINUTES,
      state: "asked_for",
    });
    const status = partOf(control, '[role="status"]', "status");
    const told = () => status.textContent.trim();
    control.snapshot = snapshotAt("I1", { breaks: TEN_MINUTES });
    await control.updateComplete;
    expect(told()).toBe("");

    control.snapshot = snapshotAt("I1", { breaks: ASKED_FOR });
    await control.updateComplete;
    control.snapshot = snapshotAt("I1", {
      breaks: TEN_MINUTES,
      state: "suspended",
    });
    await control.updateComplete;
    control.snapshot = snapshotAt("I1", { breaks: TEN_MINUTES });
    await control.updateComplete;
    expect(told()).toBe(
      "Your break did not start, because the test was paused first. After the pause, you can ask for it again.",
    );
    expect(offered(control)).toEqual(["Take a break", true]);
    goOn(control);
    await control.updateComplete;
    expect(told()).toBe("");
  },
);

test("once the time of breaks is used up, the control says so and asks for none", async () => {
  const { control, asked } = await placeControl({
    state: "none",
    secondsLeft: 0,
  });
  expect(offered(control)).toEqual(["Break time used up", false]);
  button(control).click();
  expect(asked).toEqual([]);
});

test("a break that ends a recording is taken once the candidate confirms it in a dialog, and Escape keeps recording", async () => {
  const { control, asked } = await placeControl(TEN_MINUTES);
  control.isRecording = () => true;
  const dialog = partOf(control, "dialog", "dialog") as HTMLDialogElement;
  button(control).click();
  expect(dialog.open).toBe(true);
  expect(dialog.querySelector("p")?.textContent).toBe(
    "A break ends your recording now. What was recorded for this question is kept as your answer.",
  );
  const keep = partOf(control, '[part="keep-recording"]', "way back");
  expect(control.shadowRoot?.activeElement).toBe(keep);
  keep.click();
  expect(dialog.open).toBe(false);
  button(control).click();
  await userEvent.keyboard("{Escape}");
  await expect.poll(() => dialog.open).toBe(false);
  expect(asked).toEqual([]);

  button(control).click();
  await userEvent.tab();
  await userEvent.keyboard("{Enter}");
  expect(asked).toEqual([true]);
  expect(dialog.open).toBe(false);
});

test("Enter pressed twice on the control for a break leaves the dialog that asks open, and pressed twice in it leaves it closed", async () => {
  const { control, asked } = await placeControl(TEN_MINUTES);
  control.isRecording = () => true;
  const dialog = partOf(control, "dialog", "dialog") as HTMLDialogElement;
  const start = performance.now();
  button(control).focus();
  pressEnterAt(start);
  pressEnterAt(start);
  expect(dialog.open).toBe(true);

  await userEvent.keyboard("{Tab}");
  pressEnterAt(start);
  expect(asked).toEqual([true]);
  pressEnterAt(start);
  expect(dialog.open).toBe(false);
});

test("the dialog that asks closes once the recording has ended by itself", async () => {
  const { control, asked } = await placeControl(TEN_MINUTES);
  let isRecording = true;
  control.isRecording = () => isRecording;
  button(control).click();
  const dialog = partOf(control, "dialog", "dialog") as HTMLDialogElement;
  expect(dialog.open).toBe(true);
  isRecording = false;
  control.snapshot = snapshotAt("I1", { breaks: TEN_MINUTES });
  await control.updateComplete;
  expect(dialog.open).toBe(false);
  expect(asked).toEqual([]);
});

/** The screen of a break of `snapshot`, in `locale` where one is given. */
async function placeScreen(
  snapshot: Partial<BreakSnapshot>,
  locale?: Locale,
): Promise<ProvatiaBreak> {
  const screen = document.createElement("provatia-break");
  screen.snapshot = {
    breaks: { state: "running", secondsLeft: 540 },
    timers: [],
    untilDeliveryEnd: undefined,
    deliveryEndComesFirst: false,
    isConnected: true,
    ...snapshot,
  };
  if (locale !== undefined) {
    screen.locale = locale;
  }
  placeInPage(screen);
  await screen.updateComplete;
  return screen;
}

/** What a screen reader says of the heading of `screen` after its words. */
function describedBy(screen: ProvatiaBreak): string {
  const ids = screen.shadowRoot
    ?.querySelector("h2")
    ?.getAttribute("aria-describedby");
  return (ids?.split(" ") ?? [])
    .map((id) => screen.shadowRoot?.getElementById(id)?.textContent.trim())
    .join(", ");
}

/** What `screen` shows, its control included, a block to a line. */
function shown(screen: ProvatiaBreak): string[] {
  return [...(screen.shadowRoot?.querySelectorAll("h2, p, button") ?? [])].map(
    (block) => block.textContent.replace(/\s+/g, " ").trim(),
  );
}

test("on a break, the screen says that the time stands still, with the time left of the breaks and until the delivery's end", async () => {
  const screen = await placeScreen({
    untilDeliveryEnd: 3600,
    deliveryEndComesFirst: true,
  });
  expect(shown(screen)).toEqual([
    "You are on a break. Your time stands still.",
    "09:00 of break time left",
    "The test closes for everyone in 1:00:00",
    "Go on with the test",
  ]);
  screen.locale = INDONESIAN;
  await screen.updateComplete;
  expect(shown(screen)).toEqual([
    "Anda sedang istirahat. Waktu tes Anda tidak berkurang.",
    "Sisa waktu istirahat 09.00",
    "Tes ditutup untuk semua peserta 1.00.00 lagi",
    "Lanjutkan tes",
  ]);
});

/** player/shell#Times heard on a break */
test("the heading of a break is described by the time left of the breaks and the time until the test closes for everyone, each where it is shown", async () => {
  const near = { untilDeliveryEnd: 3600, deliveryEndComesFirst: true };
  const closes = "The test closes for everyone in 1:00:00";
  expect(describedBy(await placeScreen(near))).toBe(
    `09:00 of break time left, ${closes}`,
  );
  const unlimited = { state: "running", secondsLeft: undefined } as const;
  expect(describedBy(await placeScreen({ ...near, breaks: unlimited }))).toBe(
    closes,
  );
  const over = { state: "none", secondsLeft: undefined } as const;
  expect(describedBy(await placeScreen({ ...near, breaks: over }))).toBe("");
});

test("a break without a limit shows no time in a delivery without an end, or with one that nobody comes to", async () => {
  for (const untilDeliveryEnd of [undefined, 3600]) {
    expect(
      shown(
        await placeScreen({
          breaks: { state: "running", secondsLeft: undefined },
          untilDeliveryEnd,
        }),
      ),
    ).toEqual([
      "You are on a break. Your time stands still.",
      "Go on with the test",
    ]);
  }
});

test("the last minute is told in the status region from 60 seconds, once, and no time is", async () => {
  const screen = await placeScreen({
    breaks: { state: "running", secondsLeft: 61 },
  });
  const status = partOf(screen, '[role="status"]', "status");
  const told = () => status.querySelector('[data-notice="last-minute"]');
  expect(told()).toBeNull();
  screen.snapshot = {
    timers: [],
    untilDeliveryEnd: undefined,
    deliveryEndComesFirst: false,
    isConnected: true,
    breaks: { state: "running", secondsLeft: 60 },
  };
  await screen.updateComplete;
  const notice = told();
  expect(notice?.textContent.trim()).toBe(
    "The last minute of your break time has begun. After it, the time of the test runs again by itself.",
  );
  screen.snapshot = {
    ...screen.snapshot,
    breaks: { state: "running", secondsLeft: 59 },
  };
  await screen.updateComplete;
  expect(told()).toBe(notice);
  expect(
    partOf(screen, ".left", "time").closest('[role="status"], [aria-live]'),
  ).toBeNull();
});

test("a break that has ended is told in the heading, which is in the status region, with the time left in the test, and the control and its focus stay", async () => {
  const screen = await placeScreen({
    breaks: { state: "running", secondsLeft: 1 },
  });
  const back = partOf(screen, '[part="return"]', "way back");
  back.focus();
  screen.snapshot = {
    breaks: { state: "none", secondsLeft: 0 },
    timers: [
      { unit: "section", identifier: "S1", seconds: 60, running: true },
      { unit: "test", identifier: "T", seconds: 725, running: true },
    ],
    untilDeliveryEnd: 3600,
    deliveryEndComesFirst: false,
    isConnected: true,
  };
  await screen.updateComplete;
  expect(shown(screen)).toEqual([
    "Your break is over. The time of the test is running.",
    "12:05 left in the test",
    "Go on with the test",
  ]);
  expect(
    screen.shadowRoot?.querySelector("h2")?.closest('[role="status"]'),
  ).not.toBeNull();
  expect(screen.shadowRoot?.activeElement).toBe(back);
});

test("without a connection the screen says when the candidate can go on, and the control asks once", async () => {
  const screen = await placeScreen({ isConnected: false });
  expect(shown(screen)).toContain(
    "You are offline. You can go on with the test once the network is back.",
  );
  let asked = 0;
  screen.addEventListener("provatia-return-from-break", () => {
    asked += 1;
  });
  const back = partOf(screen, '[part="return"]', "way back");
  back.click();
  screen.busy = true;
  await screen.updateComplete;
  back.click();
  expect(asked).toBe(1);
  expect(back.getAttribute("aria-disabled")).toBe("true");
});

/** player/shell#Return asked for without a connection */
test("a return asked for without a connection is told as asked for, and the time no longer as standing still, until the kernel answers", async () => {
  const screen = await placeScreen({ isConnected: false });
  screen.busy = true;
  await screen.updateComplete;
  expect(shown(screen).slice(0, 2)).toEqual([
    "You have asked to go on with the test.",
    "You are offline. The question opens by itself once the network is back. The time of the test may already be running.",
  ]);
});

/** player/shell#Limit reached without a connection */
test("a limit reached without a connection is told as the end of the break, with no time left in the test, which the device cannot know", async () => {
  const screen = await placeScreen({
    breaks: { state: "running", secondsLeft: 0 },
    timers: [{ unit: "test", identifier: "T", seconds: 725, running: true }],
    untilDeliveryEnd: 3600,
    isConnected: false,
  });
  expect(shown(screen)).toEqual([
    "Your break is over. The time of the test is running.",
    "You are offline. You can go on with the test once the network is back.",
    "Go on with the test",
  ]);
});

/** player/shell#Times heard on a break */
test("the screen takes the focus at its heading, which the time left of the breaks describes while there is one", async () => {
  const screen = await placeScreen({
    breaks: { state: "running", secondsLeft: 40 },
  });
  screen.focus();
  expect(screen.shadowRoot?.activeElement?.localName).toBe("h2");
  expect(describedBy(screen)).toBe("00:40 of break time left");
  const { snapshot } = screen;
  for (const breaks of [
    { state: "running", secondsLeft: undefined },
    { state: "none", secondsLeft: 0 },
  ] as const) {
    screen.snapshot = snapshot && { ...snapshot, breaks };
    await screen.updateComplete;
    expect(describedBy(screen)).toBe("");
  }
});
