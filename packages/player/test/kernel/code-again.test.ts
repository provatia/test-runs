/**
 * Code that the candidate waits for and that does not load at first, as on a
 * network that drops some requests.
 */
import {
  findThroughShadowRoots,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import { SAMPLE } from "@provatia/kernel-testing/test-packages";
import { ENGLISH } from "@provatia/player-components/locales";
import { expect, test, vi } from "vitest";

import {
  askForCheck,
  failuresOf,
  noticesOf,
  openPlayer,
} from "./placed-player.ts";

const network = vi.hoisted(() => ({
  /** The function of `@provatia/player-components` whose code does not load. */
  broken: "",
  /** How often that code was asked for. */
  asked: 0,
}));

/** `load`, of the name `name`, which rejects while the network is broken for it. */
function overNetwork<Given extends unknown[], Part>(
  name: string,
  load: (...given: Given) => Promise<Part>,
): (...given: Given) => Promise<Part> {
  return (...given) => {
    if (network.broken !== name) {
      return load(...given);
    }
    network.asked += 1;
    return Promise.reject(new TypeError("error loading the module"));
  };
}

vi.mock(import("@provatia/player-components"), async (importOriginal) => {
  const components = await importOriginal();
  return {
    ...components,
    loadLaterComponents: overNetwork(
      "loadLaterComponents",
      components.loadLaterComponents,
    ),
    loadLocale: overNetwork("loadLocale", components.loadLocale),
  };
});

/** player/shell#Words that do not load at first */
test("the words that did not load as the attempt was opened are asked for again by themselves, and the first question is shown", async () => {
  Object.assign(network, { broken: "loadLocale", asked: 0 });
  const element = await openPlayer(SAMPLE);
  const failures = failuresOf(element);
  await expect.poll(() => network.asked).toBeGreaterThan(0);
  network.broken = "";
  await whenShown(element, "nav");
  expect(failures).toEqual([new TypeError("error loading the module")]);
});

/** player/shell#Page before the end that does not load at first */
test("the page before the end that did not load is asked for again by itself, of which the candidate is told, and takes the focus", async () => {
  Object.assign(network, { broken: "loadLaterComponents", asked: 0 });
  const element = await openPlayer(SAMPLE, { endsInSeconds: 600 });
  const failures = failuresOf(element);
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
  network.broken = "";
  const page = await whenShown(element, "provatia-answer-check:defined");
  await expect.poll(() => page.checkVisibility()).toBe(true);
  await expect.poll(() => page.matches(":focus-within")).toBe(true);
  expect(noticesOf(element)).not.toContain(ENGLISH.strings.notices.slow);
  expect(failures).toEqual([new TypeError("error loading the module")]);
});
