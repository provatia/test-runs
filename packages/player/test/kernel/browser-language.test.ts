/**
 * A page that names no language, in a browser that prefers Indonesian, in a
 * page of its own that imports no locale itself.
 */
import {
  findThroughShadowRoots,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import { MAX_WAIT_MILLISECONDS } from "@provatia/kernel-testing/waits";
import { expect, onTestFinished, test } from "vitest";

// Defines the player.
import "../../src/index.ts";

import { interceptRequests, openPlayer } from "./placed-player.ts";

/** Has the browser prefer Indonesian until the test finishes. */
function preferIndonesian(): void {
  Object.defineProperty(navigator, "languages", {
    value: ["id-ID", "id"],
    configurable: true,
  });
  onTestFinished(() => {
    Reflect.deleteProperty(navigator, "languages");
  });
}

/** The locales whose modules the page has requested, by file name. */
function requestedLocales(): string[] {
  return performance
    .getEntriesByType("resource")
    .map(({ name }) => /\/locales\/(english|indonesian)\./.exec(name)?.[1])
    .filter((locale) => locale !== undefined);
}

/** The language of the words `player` shows, as its own elements state it. */
function shownLanguage(player: HTMLElement): string | null | undefined {
  return findThroughShadowRoots(player, "#item-label")?.getAttribute("lang");
}

/** player/performance#Slow opening in the browser's language */
test("an opening of a PNP document that asks for Indonesian, told as slow before the document is read, is told in the browser's Indonesian, and loads no other words", async () => {
  preferIndonesian();
  const page: { player?: HTMLElement } = {};
  // The candidate session, which holds the PNP document, comes once the
  // player has told that the attempt is still opening.
  interceptRequests(
    ({ method, url }) =>
      method === "GET" && url.endsWith("/v1/candidate-session"),
    async (send) => {
      await expect
        .poll(
          () =>
            page.player === undefined
              ? undefined
              : findThroughShadowRoots(
                  page.player,
                  '[role="status"].state',
                )?.textContent.trim(),
          { timeout: MAX_WAIT_MILLISECONDS },
        )
        .toBeTruthy();
      return send();
    },
  );
  const shown = await openPlayer(PLANETS, {
    pnpDocument: pnpDocument('<language-of-interface xml:lang="id"/>'),
  });
  page.player = shown;
  await expect
    .poll(
      () =>
        findThroughShadowRoots(shown, '[role="status"].state')?.getAttribute(
          "lang",
        ),
      { timeout: MAX_WAIT_MILLISECONDS },
    )
    .toBe("id");
  await whenShown(shown, '[data-choice-identifier="ChoiceA"]');
  expect(requestedLocales()).toEqual(["indonesian"]);
});

/** player/design-system#Interface language of the browser */
test("a PNP document that names no interface language is shown in the language the browser prefers", async () => {
  preferIndonesian();
  const shown = await openPlayer(PLANETS);
  await whenShown(shown, '[data-choice-identifier="ChoiceA"]');
  expect(shownLanguage(shown)).toBe("id");
});
