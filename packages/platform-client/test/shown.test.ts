import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { whenShownAfter } from "../src/shown.ts";

/** A stand-in for the page's document, shown or hidden by each test. */
const page = Object.assign(new EventTarget(), {
  visibilityState: "visible",
  turn(visibilityState: "visible" | "hidden"): void {
    page.visibilityState = visibilityState;
    page.dispatchEvent(new Event("visibilitychange"));
  },
});

/** A stand-in for the page's window, which hears of the connection. */
const device = new EventTarget();

beforeEach(() => {
  vi.useFakeTimers();
  page.visibilityState = "visible";
  vi.stubGlobal("document", page);
  vi.stubGlobal("window", device);
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

test("what is due is called once after its time while the page is shown", () => {
  const due = vi.fn();
  whenShownAfter(2000, due);
  vi.advanceTimersByTime(1999);
  expect(due).not.toHaveBeenCalled();
  vi.advanceTimersByTime(1);
  expect(due).toHaveBeenCalledTimes(1);
  page.turn("hidden");
  page.turn("visible");
  expect(due).toHaveBeenCalledTimes(1);
});

test("a page hidden meanwhile, or from the start, calls it when it is shown, and not before", () => {
  const due = vi.fn();
  whenShownAfter(2000, due);
  page.turn("hidden");
  whenShownAfter(2000, due);
  vi.advanceTimersByTime(600_000);
  expect(due).not.toHaveBeenCalled();
  page.turn("visible");
  expect(due).toHaveBeenCalledTimes(2);
});

test("a page that is shown calls it as the device comes online, and a hidden one once it is shown", () => {
  const due = vi.fn();
  whenShownAfter(2000, due);
  device.dispatchEvent(new Event("online"));
  expect(due).toHaveBeenCalledTimes(1);
  page.turn("hidden");
  whenShownAfter(2000, due);
  device.dispatchEvent(new Event("online"));
  expect(due).toHaveBeenCalledTimes(1);
  page.turn("visible");
  expect(due).toHaveBeenCalledTimes(2);
  vi.advanceTimersByTime(2000);
  expect(due).toHaveBeenCalledTimes(2);
});

test("what is called off is not called", () => {
  const due = vi.fn();
  whenShownAfter(2000, due)();
  device.dispatchEvent(new Event("online"));
  page.turn("hidden");
  page.turn("visible");
  vi.advanceTimersByTime(2000);
  expect(due).not.toHaveBeenCalled();
});
