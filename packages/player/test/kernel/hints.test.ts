/**
 * Questions with tries left whose recording plays, or whose spoken answer is
 * recorded, as the candidate asks for a hint or has their answer checked.
 */
import {
  findThroughShadowRoots,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import type { ResponseId } from "@provatia/kernel-client";
import {
  resumeAttempt,
  suspendAttempt,
} from "@provatia/kernel-testing/management";
import { ResponseChangedEvent } from "@provatia/player-components";
import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";
import { expect, test } from "vitest";
import { commands, userEvent } from "vitest/browser";

import type { ProvatiaPlayer } from "../../src/index.ts";
import {
  candidateClient,
  moveTo,
  noticesOf,
  placePlayer,
  recordASecond,
  textOf,
} from "./placed-player.ts";

const HINT = "It is the brightest of them.";
const EXPLANATION = "Venus follows the Sun as it sets.";

/** Has `player` show the hint of its question. */
async function askForHint(player: ProvatiaPlayer): Promise<void> {
  const hint = await whenShown(player, '[data-response-identifier="HINT"]');
  await userEvent.click(await whenShown(hint, "button"));
  await expect.poll(() => textOf(player, ".qti-feedback-block")).toBe(HINT);
}

/** Has the answer `choice` checked. */
async function check(player: ProvatiaPlayer, choice: string): Promise<void> {
  // Sooner, it would pass for the second of a double press.
  await new Promise((passed) => {
    setTimeout(passed, DOUBLE_CLICK_MILLISECONDS);
  });
  await userEvent.click(
    await whenShown(player, `[data-choice-identifier="${choice}"]`),
  );
  await userEvent.click(await whenShown(player, '[part="check-answer"]'));
  await expect
    .poll(() => textOf(player, ".qti-feedback-block"))
    .toBe(EXPLANATION);
}

/**
 * player/rendering#Recording that plays as the attempt is paused
 * player/rendering#Hint while a recording plays
 */
test("a recording played once stops as a client suspends the attempt, goes on from its place, and plays on through a hint and a check, as one play", async () => {
  const { attempt, candidateSessionToken } =
    await commands.startQuestionsWithHints();
  await moveTo(candidateSessionToken, "HEARD");
  const player = placePlayer(candidateSessionToken);
  const media = (await whenShown(player, "audio")) as HTMLAudioElement;
  const play = await whenShown(player, "[data-play]");
  await userEvent.click(play);
  await expect.poll(() => media.currentTime).toBeGreaterThan(1);

  await suspendAttempt(attempt);
  await expect.poll(() => media.paused).toBe(true);
  const reached = media.currentTime;
  await expect.poll(() => play.getAttribute("aria-disabled")).toBe("true");
  await resumeAttempt(attempt);
  await expect.poll(() => play.getAttribute("aria-disabled")).toBeNull();
  expect(media.currentTime).toBeCloseTo(reached, 1);
  await userEvent.click(play);
  await expect.poll(() => media.currentTime).toBeGreaterThan(reached + 0.2);

  const stopped: string[] = [];
  media.addEventListener("pause", () => stopped.push("pause"));
  await askForHint(player);
  await check(player, "ChoiceB");
  const heard = media.currentTime;
  await expect.poll(() => media.currentTime).toBeGreaterThan(heard + 0.2);
  expect(findThroughShadowRoots(player, "audio")).toBe(media);
  expect(stopped).toEqual([]);
  const client = await candidateClient(candidateSessionToken);
  expect((await client.item()).responses).toMatchObject({
    PLAYS: { base: { integer: 1 } },
  });
});

/**
 * player/rendering#Hint while an answer is recorded
 * player/rendering#Last try while an answer is recorded
 */
test("a spoken answer is recorded on through a hint and a check, and the last try takes what was said until then", async () => {
  const { candidateSessionToken } = await commands.startQuestionsWithHints();
  await moveTo(candidateSessionToken, "SAID");
  const player = placePlayer(candidateSessionToken);
  const states: (string | undefined)[] = [];
  player.addEventListener(ResponseChangedEvent.type, ({ state }) => {
    if (state !== undefined) {
      states.push(state);
    }
  });
  await recordASecond(player);
  const recording = findThroughShadowRoots(
    player,
    "provatia-recording-interaction",
  );
  await askForHint(player);
  await check(player, "ChoiceB");
  expect(findThroughShadowRoots(player, "provatia-recording-interaction")).toBe(
    recording,
  );
  expect(states).toEqual(["recording"]);

  await check(player, "ChoiceA");
  await expect.poll(() => states).toEqual(["recording", "recorded"]);
  const client = await candidateClient(candidateSessionToken);
  await expect
    .poll(async () => (await client.item()).item_state)
    .toBe("closed");
  expect((await client.item()).responses["SPEECH" as ResponseId]).toEqual({
    base: { file: expect.anything() as unknown },
  });
  expect(noticesOf(player)).toEqual([]);
});
