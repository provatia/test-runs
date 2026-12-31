import { whenShown } from "@provatia/browser-testing/shadow-roots";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { TIMING } from "@provatia/kernel-testing/test-packages";
import { ENGLISH } from "@provatia/player-components/locales";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import "../../src/index.ts";
import {
  interceptRequests,
  noticesOf,
  placePlayer,
  textOf,
} from "./placed-player.ts";

/** player/shell#Refused response */
test("when the kernel refuses a held response because time had elapsed, the player tells which response and why", async () => {
  const { candidateSessionToken } = await startAttemptOf(TIMING);
  // Saves wait until the section's time has run out, so that the response
  // is held until then.
  const elapsed = Promise.withResolvers<undefined>();
  interceptRequests(
    ({ method, url }) => method === "POST" && url.endsWith("/responses"),
    (send) => elapsed.promise.then(send),
  );
  const element = placePlayer(candidateSessionToken);
  await userEvent.click(
    await whenShown(element, '[data-choice-identifier="ChoiceA"]'),
  );
  // The section's time stands at zero until the kernel, which looks once a
  // second, opens the next section, whose question shows the time of the test
  // alone: for too short a moment, at times, for a poll to see it.
  await expect
    .poll(() => textOf(element, '[part="limit"]'))
    .toMatch(/^(Warm-up 00:00|0\d:\d\d)$/);
  elapsed.resolve(undefined);
  await expect
    .poll(() => noticesOf(element))
    .toContain(ENGLISH.strings.notices.unsaved.closed({ first: 1, last: 1 }));
});
