import {
  allThroughShadowRoots,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import { providedAttempt } from "@provatia/kernel-testing/provided";
import type { ProvatiaItem } from "@provatia/player-components";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import "../../src/index.ts";
import type { ProvatiaPlayer } from "../../src/index.ts";
import { placePlayer } from "./placed-player.ts";

/**
 * The item renderer of a player of the attempt `opening` names, once it
 * shows the attempt's first item.
 */
async function firstItemShown(
  opening: string,
): Promise<{ element: ProvatiaPlayer; item: ProvatiaItem }> {
  const element = placePlayer(providedAttempt(opening).candidateSessionToken);
  await whenShown(element, "[data-choice-identifier]");
  const item = element.shadowRoot?.querySelector("provatia-item");
  if (item == null) {
    throw new Error("the player shows no item renderer");
  }
  return { element, item };
}

/**
 * The supports the player of `element` offers the candidate to turn on and
 * off, each with whether its toggle is pressed.
 */
function toggles(element: ProvatiaPlayer): Record<string, boolean> {
  const pressed: [string, boolean][] = [
    ...(element.shadowRoot?.querySelectorAll("provatia-support-toggle") ?? []),
  ].flatMap((toggle) =>
    toggle.support === undefined ? [] : [[toggle.support, toggle.isOn]],
  );
  return Object.fromEntries(pressed);
}

/** player/accessibility#Support activated at initialisation */
test("a support the PNP document activates at initialisation is on when the first item is shown, before any action", async () => {
  const { element, item } = await firstItemShown("line-reader-active");
  expect([...item.supports.names]).toEqual(["line-reader"]);
  expect(toggles(element)).toEqual({ "line-reader": true });
});

/** player/accessibility#Support offered as an option */
test("a support the PNP document offers as an option is off when the attempt loads, and the candidate turns it on", async () => {
  const { element, item } = await firstItemShown("magnification-offered");
  expect([...item.supports.names]).toEqual([]);
  expect(toggles(element)).toEqual({ magnification: false });
  const toggle = await whenShown(element, '[part="toggle"]');
  await userEvent.click(toggle);
  await expect.poll(() => [...item.supports.names]).toEqual(["magnification"]);
  expect(toggles(element)).toEqual({ magnification: true });
  expect(toggle.getAttribute("aria-pressed")).toBe("true");
});

/** player/accessibility#Support turned off again */
test("a support turned off again leaves the item and the player around it as they were", async () => {
  const { element, item } = await firstItemShown("text-appearance-offered");
  const look = () => [
    getComputedStyle(item).fontSize,
    getComputedStyle(element).backgroundColor,
  ];
  const before = look();
  const toggle = await whenShown(element, '[part="toggle"]');
  await userEvent.click(toggle);
  await expect.poll(look).toEqual(["24px", "rgb(0, 0, 0)"]);
  await userEvent.click(toggle);
  await expect.poll(look).toEqual(before);
});

/** player/accessibility#Prohibited support */
test("a support the PNP document both offers and prohibits is neither on nor offered", async () => {
  const { element, item } = await firstItemShown("spoken-prohibited");
  expect([...item.supports.names]).toEqual([]);
  expect(toggles(element)).toEqual({});
});

/** player/accessibility#Support not mentioned */
test("a support the PNP document holds and names in no support set is neither on nor offered, and no other is", async () => {
  const { element, item } = await firstItemShown("magnification-mentioned");
  expect([...item.supports.names]).toEqual([]);
  expect(toggles(element)).toEqual({});
});

/** player/accessibility#Spoken through the screen reader */
test("a player whose PNP document activates spoken with no reading type offers no read-aloud control and speaks nothing", async () => {
  const speaking = vi.spyOn(speechSynthesis, "speak");
  onTestFinished(() => {
    speaking.mockRestore();
  });
  const { element, item } = await firstItemShown("spoken-screen-reader");
  expect(toggles(element)).toEqual({});
  expect(item.shadowRoot?.querySelector('[part="read-aloud"]')).toBeNull();
  await userEvent.click(item);
  expect(speaking).not.toHaveBeenCalled();
});

test("a player whose PNP document offers reading aloud by the computer offers it, and the item is read aloud once it is on", async () => {
  const { element, item } = await firstItemShown("read-aloud-offered");
  expect(toggles(element)).toEqual({ spoken: false });
  expect(item.shadowRoot?.querySelector('[part="read-aloud"]')).toBeNull();
  const toggle = await whenShown(element, '[part="toggle"]');
  await userEvent.click(toggle);
  await expect
    .poll(() => item.shadowRoot?.querySelector('[part="read-aloud"]'))
    .not.toBeNull();
  const spoken: string[] = [];
  const speaking = vi
    .spyOn(speechSynthesis, "speak")
    .mockImplementation((utterance) => {
      spoken.push(utterance.text);
      utterance.dispatchEvent(new Event("end"));
    });
  onTestFinished(() => {
    speaking.mockRestore();
  });
  const readAloud = item.shadowRoot?.querySelector<HTMLElement>(
    '[part="read-aloud"]',
  );
  if (readAloud == null) {
    throw new Error("the item shows no read-aloud control");
  }
  await userEvent.click(readAloud);
  await expect.poll(() => spoken.length).toBeGreaterThan(0);
});

/**
 * The names of the tokens the stylesheet of the tokens gives the variant
 * `variant`, in the rule of the elements that name it.
 */
function tokensOfVariant(variant: string): string[] {
  const rule = [...document.styleSheets]
    .flatMap((sheet) => [...sheet.cssRules])
    .find(
      (candidate): candidate is CSSStyleRule =>
        candidate instanceof CSSStyleRule &&
        candidate.selectorText === `[data-provatia-variant="${variant}"]`,
    );
  return [...(rule?.style ?? [])].filter((name) => name.startsWith("--"));
}

/** player/accessibility#High-contrast theme */
test("a player whose PNP document activates high contrast renders every component with the high-contrast variant's token values", async () => {
  const { element } = await firstItemShown("high-contrast-active");
  await expect
    .poll(() => element.getAttribute("data-provatia-variant"))
    .toBe("high-contrast");
  const probe = document.createElement("div");
  probe.setAttribute("data-provatia-variant", "high-contrast");
  document.body.append(probe);
  onTestFinished(() => {
    probe.remove();
  });
  const tokens = tokensOfVariant("high-contrast");
  const valuesAt = (at: Element) =>
    tokens.map((name) => getComputedStyle(at).getPropertyValue(name));
  expect(tokens).not.toEqual([]);
  await whenShown(element, '[part="next"]');
  const components = [
    element,
    ...allThroughShadowRoots(element.shadowRoot ?? element, "*").filter(
      (shown) => shown.localName.startsWith("provatia-"),
    ),
  ];
  expect(components.length).toBeGreaterThan(5);
  for (const component of components) {
    expect([component.localName, valuesAt(component)]).toEqual([
      component.localName,
      valuesAt(probe),
    ]);
  }
});

/** player/accessibility#Attempt without a PNP document */
test("an attempt without a PNP document turns on and offers no support, but highlighting", async () => {
  const { element, item } = await firstItemShown("unrequested");
  expect([...item.supports.names]).toEqual([]);
  expect(toggles(element)).toEqual({});
  expect(
    [
      ...(element.shadowRoot?.querySelectorAll(
        "provatia-toolbar > :not(slot)",
      ) ?? []),
    ].map((control) => control.textContent.trim()),
  ).toEqual(["Highlight"]);
});
