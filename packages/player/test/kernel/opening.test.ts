import { nextEvent } from "@provatia/browser-testing/events";
import {
  findThroughShadowRoots,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import { providedAttempt } from "@provatia/kernel-testing/provided";
import { ENGLISH } from "@provatia/player-components/locales";
import { INDONESIAN } from "@provatia/player-components/locales";
import { expect, inject, onTestFinished, test } from "vitest";

import { AttemptLoadedEvent, PlayerFailedEvent } from "../../src/index.ts";
import {
  interceptRequests,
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
  const replaced = providedAttempt("replaced");
  const replacing = providedAttempt("replacing");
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
  const { attempt, candidateSessionToken } = providedAttempt("moved");
  const element = placePlayer(candidateSessionToken);
  await nextEvent(element, AttemptLoadedEvent.type);
  const reloaded = nextEvent<AttemptLoadedEvent>(
    element,
    AttemptLoadedEvent.type,
  );
  const container = document.createElement("div");
  document.body.append(container);
  onTestFinished(() => {
    container.remove();
  });
  container.append(element);
  expect((await reloaded).attempt).toBe(attempt);
  await expect.poll(() => waiting(requests, attempt)).toHaveLength(1);
});

/** player/shell#Opened without a connection */
test("an attempt opened without a connection is said to open by itself, and opens as the device is online again", async () => {
  let isOffline = true;
  interceptRequests(
    () => isOffline,
    () => Promise.reject(new TypeError("Failed to fetch")),
  );
  const element = placePlayer(
    providedAttempt("opened-offline").candidateSessionToken,
  );
  const errors: Event[] = [];
  element.addEventListener(PlayerFailedEvent.type, (event) => {
    errors.push(event);
  });
  await expect
    .poll(() => textOf(element, '[role="status"].state'))
    .toBe(ENGLISH.strings.player.opening);
  isOffline = false;
  window.dispatchEvent(new Event("online"));
  await whenShown(element, '[data-choice-identifier="ChoiceB"]');
  expect(textOf(element, '[role="status"].state')).toBe("");
  expect(errors).toEqual([]);
});

test("a page that is shown again asks at once where the attempt stands, as the device may have slept", async () => {
  const requests = recordRequests();
  const element = placePlayer(
    providedAttempt("shown-again").candidateSessionToken,
  );
  await whenShown(element, '[data-choice-identifier="ChoiceB"]');
  const asked = () => requests().filter(({ url }) => url.endsWith("/state"));
  expect(asked()).toEqual([]);
  document.dispatchEvent(new Event("visibilitychange"));
  await expect.poll(() => asked().length).toBe(1);
});

/** player/composition#Player without an attempt */
test("a player without a base URL or a candidate session token sends no request and tells, as a status in its locale, that it has no test to show, until both are given", async () => {
  const requests = recordRequests();
  const { attempt, candidateSessionToken } = providedAttempt("configured");
  const element = document.createElement("provatia-player");
  document.body.append(element);
  onTestFinished(() => {
    element.remove();
  });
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
