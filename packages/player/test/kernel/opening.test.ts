import { nextEvent } from "@provatia/browser-testing/events";
import {
  findThroughShadowRoots,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import { ENGLISH } from "@provatia/player-components/locales";
import { INDONESIAN } from "@provatia/player-components/locales";
import { expect, inject, onTestFinished, test, vi } from "vitest";

import { AttemptLoadedEvent } from "../../src/index.ts";
import {
  failuresOf,
  interceptRequests,
  openPlayer,
  placePlayer,
  recordRequests,
  type SentRequest,
  textOf,
} from "./placed-player.ts";

/** The waiting requests for the state of `attempt` not aborted. */
function waiting(requests: () => SentRequest[], attempt: string) {
  return requests().filter(
    ({ url, signal }) =>
      url.includes(`/attempts/${attempt}/state?`) && signal?.aborted !== true,
  );
}

test("a player given another candidate session token while opening closes the attempt it no longer shows", async () => {
  const requests = recordRequests();
  const replaced = await startAttemptOf(PLANETS);
  const replacing = await startAttemptOf(PLANETS);
  const element = placePlayer(replaced.candidateSessionToken);
  await element.updateComplete;
  const loaded = nextEvent<AttemptLoadedEvent>(
    element,
    AttemptLoadedEvent.type,
  );
  element.setAttribute("token", replacing.candidateSessionToken);
  expect((await loaded).attempt).toBe(replacing.attempt);
  await expect.poll(() => waiting(requests, replaced.attempt)).toEqual([]);
  await expect.poll(() => waiting(requests, replacing.attempt)).toHaveLength(1);
});

test("a player moved to another place in the page opens the attempt again", async () => {
  const requests = recordRequests();
  const { attempt, candidateSessionToken } = await startAttemptOf(PLANETS);
  const element = placePlayer(candidateSessionToken);
  await nextEvent(element, AttemptLoadedEvent.type);
  const reloaded = nextEvent<AttemptLoadedEvent>(
    element,
    AttemptLoadedEvent.type,
  );
  const container = document.createElement("div");
  document.body.append(container);
  onTestFinished(() => container.remove());
  container.append(element);
  expect((await reloaded).attempt).toBe(attempt);
  await expect.poll(() => waiting(requests, attempt)).toHaveLength(1);
});

/** player/shell#Opened without a connection */
test("an attempt opened without a connection is said to open by itself, and opens as the device is online again", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  let isOffline = true;
  interceptRequests(
    () => isOffline,
    () => Promise.reject(new TypeError("Failed to fetch")),
  );
  const element = await openPlayer(PLANETS);
  const failures = failuresOf(element);
  await vi.advanceTimersByTimeAsync(10_000);
  await expect
    .poll(() => textOf(element, '[role="status"].state'))
    .toBe(ENGLISH.strings.player.opening);
  // The polls below advance the clock, which would end the pause before the
  // next request.
  vi.clearAllTimers();
  isOffline = false;
  window.dispatchEvent(new Event("online"));
  await whenShown(element, '[data-choice-identifier="ChoiceB"]');
  expect(textOf(element, '[role="status"].state')).toBe("");
  expect(failures).toEqual([]);
});

test.each([
  {
    what: "a page that is shown again, as after the device slept,",
    happens: () => document.dispatchEvent(new Event("visibilitychange")),
  },
  {
    what: "a device that is online again",
    happens: () => window.dispatchEvent(new Event("online")),
  },
])("$what asks at once where the attempt stands", async ({ happens }) => {
  const requests = recordRequests();
  const element = await openPlayer(PLANETS);
  await whenShown(element, '[data-choice-identifier="ChoiceB"]');
  const asked = () => requests().filter(({ url }) => url.endsWith("/state"));
  expect(asked()).toEqual([]);
  happens();
  await expect.poll(() => asked().length).toBe(1);
});

/** player/composition#Player without an attempt */
test("a player without a base URL or a candidate session token sends no request and tells, as a status in its locale, that it has no test to show, until both are given", async () => {
  const requests = recordRequests();
  const { attempt, candidateSessionToken } = await startAttemptOf(PLANETS);
  const element = document.createElement("provatia-player");
  document.body.append(element);
  onTestFinished(() => element.remove());
  // The player's words come with a part of their own.
  const expectStatus = async (text: string, language: string) => {
    await expect
      .poll(() =>
        findThroughShadowRoots(element, '[role="status"].state')?.getAttribute(
          "lang",
        ),
      )
      .toBe(language);
    expect(textOf(element, '[role="status"].state')).toBe(text);
  };
  await expectStatus(ENGLISH.strings.player.noAttempt, "en");
  element.setAttribute("base-url", inject("kernel"));
  element.setAttribute("token", "");
  await expectStatus(ENGLISH.strings.player.noAttempt, "en");
  element.removeAttribute("base-url");
  element.setAttribute("token", candidateSessionToken);
  element.locale = INDONESIAN;
  await expectStatus(INDONESIAN.strings.player.noAttempt, "id");
  expect(requests()).toEqual([]);
  const loaded = nextEvent<AttemptLoadedEvent>(
    element,
    AttemptLoadedEvent.type,
  );
  element.setAttribute("base-url", inject("kernel"));
  expect((await loaded).attempt).toBe(attempt);
  await expectStatus("", "id");
  element.removeAttribute("token");
  await expectStatus(INDONESIAN.strings.player.noAttempt, "id");
  await expect.poll(() => waiting(requests, attempt)).toEqual([]);
});
