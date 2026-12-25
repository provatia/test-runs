/**
 * The first item of an attempt whose PNP document asks for Indonesian, in a
 * page of its own, which has loaded no Indonesian words before.
 */
import { nextEvent } from "@provatia/browser-testing/events";
import {
  findThroughShadowRoots,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import { MAX_WAIT_MILLISECONDS } from "@provatia/kernel-testing/waits";
import { INDONESIAN } from "@provatia/player-components/locales";
import { expect, test } from "vitest";

import { AttemptLoadedEvent } from "../../src/index.ts";
import { interceptRequests, openPlayer, textOf } from "./placed-player.ts";
import { englishOnly, shownTexts } from "./words.ts";

test("the question of a PNP document that asks for Indonesian is shown in its words from its first update, and none in English", async () => {
  // The attempt opens once the player has told, in the browser's English,
  // that the attempt is still opening, before it knows the candidate's
  // language, which it tells after a second.
  const page: { player?: HTMLElement } = {};
  interceptRequests(
    ({ method, url }) => method === "GET" && url.endsWith("/item"),
    async (send) => {
      await expect
        .poll(
          () =>
            page.player === undefined
              ? undefined
              : findThroughShadowRoots(page.player, '[role="status"].state'),
          { timeout: MAX_WAIT_MILLISECONDS },
        )
        .toBeDefined();
      return send();
    },
  );
  const shown = await openPlayer(PLANETS, {
    pnpDocument: pnpDocument('<language-of-interface xml:lang="id"/>'),
  });
  page.player = shown;
  // The question is shown as the attempt is loaded, in the words of the
  // candidate's language from its first update.
  await nextEvent(shown, AttemptLoadedEvent.type);
  await shown.updateComplete;
  expect(textOf(shown, '[part="next"]')).toBe(
    INDONESIAN.strings.navigation.next,
  );
  await whenShown(shown, '[data-choice-identifier="ChoiceA"]');
  const english = englishOnly();
  expect(shownTexts(shown).filter((text) => english.has(text))).toEqual([]);
});
