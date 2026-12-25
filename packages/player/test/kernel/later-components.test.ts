/**
 * An attempt whose first question is left before the components that no first
 * question needs have loaded, as on a slow connection.
 */
import {
  findThroughShadowRoots,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import type * as PlayerComponents from "@provatia/player-components";
import { expect, test, vi } from "vitest";
import { commands } from "vitest/browser";

import { AttemptCompletedEvent, PlayerFailedEvent } from "../../src/index.ts";
import { candidateClient, moveTo, placePlayer } from "./placed-player.ts";

vi.mock(import("@provatia/player-components"), async (importOriginal) => ({
  ...(await importOriginal()),
  loadLaterComponents: (): ReturnType<
    typeof PlayerComponents.loadLaterComponents
  > => new Promise(() => undefined),
}));

test("a client's end of an attempt whose comment has not loaded reaches the candidate and the host, and ends the use of the microphone", async () => {
  const { attempt, candidateSessionToken } =
    await commands.startAttemptWithBreaks();
  await moveTo(candidateSessionToken, "SPOKEN");
  const element = placePlayer(candidateSessionToken);
  const failures: Error[] = [];
  element.addEventListener(PlayerFailedEvent.type, ({ error }) => {
    failures.push(error);
  });
  let end: AttemptCompletedEvent | undefined;
  element.addEventListener(AttemptCompletedEvent.type, (event) => {
    end = event;
  });
  await whenShown(element, "[data-phase]");
  // Unknown to the browser until its code has loaded.
  await whenShown(element, "provatia-comment:not(:defined)");
  await (await candidateClient(candidateSessionToken)).end();
  await expect.poll(() => end).toMatchObject({ attempt });
  expect(failures).toEqual([]);
  await whenShown(element, ".over h2");
  expect(findThroughShadowRoots(element, "[data-phase]")).toBeUndefined();
});
