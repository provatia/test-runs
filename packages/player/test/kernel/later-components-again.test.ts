/**
 * The end asked for where the code of the page before it does not load at
 * first, as on a network that drops some requests.
 */
import {
  findThroughShadowRoots,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { SAMPLE } from "@provatia/kernel-testing/test-packages";
import type * as PlayerComponents from "@provatia/player-components";
import { ENGLISH } from "@provatia/player-components/locales";
import { expect, test, vi } from "vitest";

import { PlayerFailedEvent } from "../../src/index.ts";
import { askForCheck, noticesOf, placePlayer } from "./placed-player.ts";

const network = vi.hoisted(() => ({ isBroken: true, asked: 0 }));

vi.mock(import("@provatia/player-components"), async (importOriginal) => {
  const components = await importOriginal();
  return {
    ...components,
    loadLaterComponents: (
      locale,
    ): ReturnType<typeof PlayerComponents.loadLaterComponents> => {
      network.asked += 1;
      return network.isBroken
        ? Promise.reject(new TypeError("error loading the module"))
        : components.loadLaterComponents(locale);
    },
  };
});

/** player/shell#Page before the end that does not load at first */
test("the page before the end that did not load is asked for again by itself, of which the candidate is told, and takes the focus", async () => {
  const { candidateSessionToken } = await startAttemptOf(SAMPLE, {
    endsInSeconds: 600,
  });
  const element = placePlayer(candidateSessionToken);
  const failures: Error[] = [];
  element.addEventListener(PlayerFailedEvent.type, ({ error }) => {
    failures.push(error);
  });
  await whenShown(element, "nav");
  // As the first question is shown.
  await expect.poll(() => network.asked).toBeGreaterThan(0);
  await askForCheck(element);
  await expect
    .poll(() => noticesOf(element))
    .toContain(ENGLISH.strings.notices.slow);
  expect(
    findThroughShadowRoots(element, "provatia-answer-check")?.checkVisibility(),
  ).not.toBe(true);
  network.isBroken = false;
  const page = await whenShown(element, "provatia-answer-check:defined");
  await expect.poll(() => page.checkVisibility()).toBe(true);
  await expect.poll(() => page.matches(":focus-within")).toBe(true);
  expect(noticesOf(element)).not.toContain(ENGLISH.strings.notices.slow);
  expect(failures).toEqual([new TypeError("error loading the module")]);
});
