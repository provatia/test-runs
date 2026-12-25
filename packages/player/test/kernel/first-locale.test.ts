/**
 * The words a page that names no language loads before the first item of an
 * attempt whose PNP document asks for Indonesian, in a page of its own that
 * imports no locale itself.
 */
import {
  findThroughShadowRoots,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import { providedAttempt } from "@provatia/kernel-testing/provided";
import { expect, test } from "vitest";

// Defines the player.
import "../../src/index.ts";

import { placePlayer } from "./placed-player.ts";

/** The locales whose modules the page has requested, by file name. */
function requestedLocales(): string[] {
  return performance
    .getEntriesByType("resource")
    .map(({ name }) => /\/locales\/(english|indonesian)\./.exec(name)?.[1])
    .filter((locale) => locale !== undefined);
}

/** player/performance#First item in the PNP document's language */
test("a page that names no language loads the words of Indonesian alone before the first item of a PNP document that asks for it, unless it tells that the attempt is still opening", async () => {
  const shown = placePlayer(
    providedAttempt("indonesian-interface-first-words").candidateSessionToken,
  );
  // An opening of more than 1 second is told before the PNP document is
  // read, in English.
  const seen = { isTold: false };
  const watching = setInterval(() => {
    const status = findThroughShadowRoots(shown, '[role="status"].state');
    seen.isTold ||= (status?.textContent.trim() ?? "") !== "";
  }, 10);
  await whenShown(shown, '[data-choice-identifier="ChoiceA"]');
  clearInterval(watching);
  expect(seen.isTold ? ["indonesian"] : requestedLocales()).toEqual([
    "indonesian",
  ]);
});
