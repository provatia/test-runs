import {
  findThroughShadowRoots,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { PLANETS, TIMING } from "@provatia/kernel-testing/test-packages";
import { loadLaterComponents, ProvatiaItem } from "@provatia/player-components";
import { ENGLISH } from "@provatia/player-components/locales";
import { expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import "../../src/index.ts";
import {
  interceptRequests,
  noticesOf,
  openPlayer,
  placePlayer,
  textOf,
} from "./placed-player.ts";

/** player/shell#Five minutes remaining */
test("when 5 minutes remain in a time limit, the player tells the candidate once, as a status", async () => {
  const { candidateSessionToken } = await startAttemptOf(TIMING);
  const element = placePlayer(candidateSessionToken);
  // The test's time passes 5 minutes 6 s after it starts: once 5:03 is
  // shown, within the wait of an attempt opened at any time before, the
  // notice follows within the next, and stays for a minute.
  await expect
    .poll(() => textOf(element, '[part="time"]'))
    .toMatch(/\b0(?:5:0[0-3]|4:\d\d)$/);
  const told = ENGLISH.strings.notices.timeLeft("5 minutes");
  await expect.poll(() => noticesOf(element)).toContain(told);
  const notice = findThroughShadowRoots(element, '[data-notice="time "]');
  // The same element 2 s of the countdown later, so that assistive technology
  // announces it once.
  const toldAt = Number(textOf(element, '[part="time"]')?.split(":").at(-1));
  await expect
    .poll(() => Number(textOf(element, '[part="time"]')?.split(":").at(-1)))
    .toBe((toldAt + 58) % 60);
  expect(findThroughShadowRoots(element, '[data-notice="time "]')).toBe(notice);
  expect(notice?.closest('[role="status"]')).not.toBeNull();
  expect(findThroughShadowRoots(element, "dialog[open]")).toBeUndefined();
});

/**
 * player/shell#Connection lost and back
 * player/shell#Save state without a connection
 */
test("when the attempt controller's requests get no answer and later get one, the player tells that the connection is lost and then back", async () => {
  let isOffline = true;
  interceptRequests(
    ({ method }) => isOffline && method === "POST",
    () => Promise.reject(new TypeError("Failed to fetch")),
  );
  const element = await openPlayer(PLANETS);
  await userEvent.click(
    await whenShown(element, '[data-choice-identifier="ChoiceB"]'),
  );
  const status = () => textOf(element, '[part="status"]');
  await expect.poll(status).toBe(ENGLISH.strings.save.kept);
  await expect
    .poll(() => noticesOf(element))
    .toEqual([ENGLISH.strings.notices.offline]);
  expect(findThroughShadowRoots(element, "dialog[open]")).toBeUndefined();
  const { ProvatiaModalFeedback, ProvatiaTestFeedback } =
    await loadLaterComponents(ENGLISH);
  const asked = await Promise.all(
    [
      ["provatia-item", ProvatiaItem] as const,
      ["provatia-test-feedback", ProvatiaTestFeedback] as const,
      ["provatia-modal-feedback", ProvatiaModalFeedback] as const,
    ].map(async ([name, component]) => {
      const shown = await whenShown(element, name);
      if (!(shown instanceof component)) {
        throw new Error(`the player shows no ${name} of its own`);
      }
      return vi.spyOn(shown, "loadAgain");
    }),
  );
  isOffline = false;
  await expect
    .poll(() => noticesOf(element))
    .toEqual([ENGLISH.strings.notices.online]);
  expect(status()).toBe(ENGLISH.strings.save.saved);
  expect(asked.map(({ mock }) => mock.calls.length)).toEqual([1, 1, 1]);
  expect(findThroughShadowRoots(element, "dialog[open]")).toBeUndefined();
});
