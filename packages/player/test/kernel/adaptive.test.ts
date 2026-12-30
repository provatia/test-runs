import {
  findThroughShadowRoots,
  focusedElement,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { activated, pnpDocument } from "@provatia/kernel-testing/pnp-document";
import {
  ADAPTIVE,
  TEMPLATES_ADAPTIVE,
  TEMPLATES_ADAPTIVE_NONLINEAR,
} from "@provatia/kernel-testing/test-packages";
import { ENGLISH } from "@provatia/player-components/locales";
import { expect, onTestFinished, test, vi } from "vitest";
import { commands, userEvent } from "vitest/browser";

import { ToolAnnouncedEvent } from "../../src/index.ts";
import { placePlayer, textOf } from "./placed-player.ts";

/** A PNP document that activates a scientific calculator at initialisation. */
const CALCULATOR_PNP_DOCUMENT = pnpDocument(
  activated(
    "calculator-on-screen",
    '<calculator-on-screen calculator-type="scientific"/>',
  ),
);

/**
 * player/shell#Slow CAT engine
 * player/shell#Question of a part whose length is open
 */
test("while the CAT engine is still selecting the next item, the player shows a waiting state, and then presents the item", async () => {
  const { candidateSessionToken } = await startAttemptOf(ADAPTIVE);
  const element = placePlayer(candidateSessionToken);
  // The engine holds each stage until the test releases it.
  await expect
    .poll(() => textOf(element, ".state"))
    .toBe(ENGLISH.strings.player.awaitingStage);
  await commands.releaseStage("createSession");
  await expect
    .poll(() => textOf(element, '[slot="prompt"]'))
    .toBe("Which planet is nearest the Sun?");
  expect(textOf(element, ".state")).toBe("");
  // How many questions follow is the engine's to say.
  expect(textOf(element, "#item-label")).toBe("Question 1");
  expect(textOf(element, '[part="numbers"]')).toBe("Question 1");

  await userEvent.click(
    await whenShown(element, '[data-choice-identifier="ChoiceA"]'),
  );
  await userEvent.click(await whenShown(element, '[part="next"]'));
  await expect
    .poll(() => textOf(element, ".state"))
    .toBe(ENGLISH.strings.player.awaitingStage);
  await commands.releaseStage("submitResults");
  await expect
    .poll(() => textOf(element, '[slot="prompt"]'))
    .toBe("Which planet has the widest rings?");
  expect(textOf(element, ".state")).toBe("");
  expect(textOf(element, "#item-label")).toBe("Question 2");
  await expect.poll(() => focusedElement()?.getAttribute("part")).toBe("item");
});

/** player/shell#CAT engine that is away */
test("while the CAT engine is away, the player says that the time stands still, and after a minute whom to tell", async () => {
  // The player counts by the page's timers and its monotonic clock.
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  const { candidateSessionToken } = await startAttemptOf(TEMPLATES_ADAPTIVE);
  const element = placePlayer(candidateSessionToken);
  const { awaitingStage, timeRests, lateStage } = ENGLISH.strings.player;
  await expect
    .poll(() => textOf(element, ".state"))
    .toBe(`${awaitingStage} ${timeRests}`);
  expect(textOf(element, '[part="time"]')).toBe("Moons 10:00");
  await vi.advanceTimersByTimeAsync(60_000);
  await expect
    .poll(() => textOf(element, ".state"))
    .toBe(`${awaitingStage} ${timeRests} ${lateStage}`);
  expect(textOf(element, '[part="time"]')).toBe("Moons 10:00");
  await commands.releaseStage("createSession");
  await whenShown(element, '[data-choice-identifier="ChoiceA"]');
  expect(textOf(element, ".state")).toBe("");
});

/**
 * player/shell#End asked for while a stage is still to come
 * player/shell#End asked for on a page of instructions before a stage still to come
 */
test("where the end waits for every answer, the page before the end leads to each stage still to come, and offers the end once none is left", async () => {
  const { candidateSessionToken } = await startAttemptOf(
    TEMPLATES_ADAPTIVE_NONLINEAR,
    { end_waits_for_answers: true },
  );
  const element = placePlayer(candidateSessionToken);
  const press = async (selector: string) =>
    userEvent.click(await whenShown(element, selector));
  const isAwaited = () =>
    expect
      .poll(() => textOf(element, ".state"))
      .toBe(ENGLISH.strings.player.awaitingStage);
  const askForTheEnd = async () => {
    await press('[part="place"]');
    // Behind the section the navigation asks for the end by the same words.
    (await whenShown(element, 'button[part="check"]')).click();
  };
  const expectMoreToFollow = async () => {
    await askForTheEnd();
    await expect
      .poll(() => textOf(element, '[part="check"] h2'))
      .toBe("More questions may follow");
    expect(
      findThroughShadowRoots(element, '[part="end-test"]'),
    ).toBeUndefined();
  };
  const open = async (place: number) => {
    await press('[part="place"]');
    await press(`[part="list"] li:nth-of-type(${String(place)}) button`);
  };
  await press('[part="next"]');
  await isAwaited();
  await commands.releaseStage("createSession");
  await press('[data-choice-identifier="ChoiceA"]');
  // From an item behind the section no move leads to its next stage.
  await open(2);
  await userEvent.fill(await whenShown(element, 'input[part="field"]'), "6");
  await expectMoreToFollow();
  await press('[part="back"]');
  // From the page before the section the next item is open.
  await open(1);
  await expect
    .poll(() => textOf(element, "#item-label"))
    .toBe("Before you begin");
  await expectMoreToFollow();
  await press('[part="go-on"]');
  for (const prompt of [
    "How many moons does Mars have?",
    "Which moon of Mars is larger?",
  ]) {
    await expect.poll(() => textOf(element, '[slot="prompt"]')).toBe(prompt);
    await press('[data-choice-identifier="ChoiceA"]');
    await askForTheEnd();
    await press('[part="go-on"]');
    await isAwaited();
    await commands.releaseStage("submitResults");
  }
  await expect.poll(() => textOf(element, ".state")).toBe("");
  await askForTheEnd();
  await whenShown(element, '[part="end-test"]');
});

/** player/accessibility#Calculator from the PNP document */
test("a calculator the PNP document activates is announced when the attempt loads, while the CAT engine is still selecting its first item", async () => {
  const { candidateSessionToken } = await startAttemptOf(ADAPTIVE, {
    pnpDocument: CALCULATOR_PNP_DOCUMENT,
  });
  const element = placePlayer(candidateSessionToken);
  const announced: (readonly [string, string | undefined])[] = [];
  element.addEventListener(ToolAnnouncedEvent.type, (event) => {
    announced.push([event.tool.name, event.tool.calculatorType]);
  });
  await expect
    .poll(() => textOf(element, ".state"))
    .toBe(ENGLISH.strings.player.awaitingStage);
  expect(announced).toEqual([["calculator", "scientific"]]);
  // The engine holds the stage until the test releases it.
  await commands.releaseStage("createSession");
  await expect
    .poll(() => textOf(element, '[slot="prompt"]'))
    .toBe("Which planet is nearest the Sun?");
  expect(announced).toEqual([["calculator", "scientific"]]);
});
