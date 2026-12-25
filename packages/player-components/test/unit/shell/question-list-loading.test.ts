/**
 * The list of questions while its code loads, in a file of its own: Vitest
 * gives each file a page, where no other test has loaded that code.
 */
import { expect, onTestFinished, test, vi } from "vitest";

import { ITEMS } from "../../../samples/attempts.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { placeInPage } from "../../placed-item.ts";

/**
 * player/shell#List asked for before it has loaded
 * player/shell#List that is never answered for
 */
test("the list is said to load once the candidate has waited a second, and to need the page reloaded after 30, unless this page alone holds an answer, and opens by itself", async () => {
  const progress = document.createElement("provatia-progress");
  progress.items = ITEMS;
  progress.position = ITEMS[0];
  progress.numbers = { first: 1, last: 1 };
  placeInPage(progress);
  await progress.updateComplete;
  const shown = (part: string) =>
    progress.shadowRoot?.querySelector<HTMLElement>(`[part="${part}"]`);
  const told = () => shown("told")?.textContent.trim();
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });

  shown("place")?.click();
  // The steps leave the browser no turn in which the code could arrive.
  vi.advanceTimersByTime(999);
  await progress.updateComplete;
  expect(told()).toBe("");
  vi.advanceTimersByTime(1);
  await progress.updateComplete;
  expect(told()).toBe(ENGLISH.strings.progress.loading);
  // Pressed again, it goes on waiting for the same request.
  shown("place")?.click();
  vi.advanceTimersByTime(28_999);
  await progress.updateComplete;
  expect(told()).toBe(ENGLISH.strings.progress.loading);
  vi.advanceTimersByTime(1);
  await progress.updateComplete;
  expect(told()).toBe(ENGLISH.strings.progress.unanswered);
  progress.hasUnstored = true;
  await progress.updateComplete;
  expect(told()).toBe(ENGLISH.strings.progress.loading);

  await expect.poll(() => shown("list")?.checkVisibility()).toBe(true);
  expect(told()).toBe("");
});
