import {
  focusedElement,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { ADAPTIVE } from "@provatia/kernel-testing/test-packages";
import { ENGLISH } from "@provatia/player-components/locales";
import { expect, test } from "vitest";
import { commands, userEvent } from "vitest/browser";

import { ToolAnnouncedEvent } from "../../src/index.ts";
import { placePlayer, textOf } from "./placed-player.ts";

/** A PNP document that activates a scientific calculator at initialisation. */
const CALCULATOR_PNP_DOCUMENT = pnpDocument(
  '<calculator-on-screen calculator-type="scientific"/><activate-at-initialization-set><calculator-on-screen/></activate-at-initialization-set>',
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
