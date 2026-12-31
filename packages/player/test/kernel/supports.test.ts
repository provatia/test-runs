import {
  allThroughShadowRoots,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { activated, pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import type { ProvatiaItem } from "@provatia/player-components";
import { SEMANTIC_TOKENS } from "@provatia/tokens";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import "../../src/index.ts";
import type { ProvatiaPlayer } from "../../src/index.ts";
import {
  chooseDisplay,
  endTest,
  openPlayer,
  placePlayer,
} from "./placed-player.ts";

/**
 * A player of an attempt whose candidate's PNP document holds `supports`, or
 * who has none, and its item renderer, once it shows the first item.
 */
async function firstItemShown(
  supports?: string,
): Promise<{ element: ProvatiaPlayer; item: ProvatiaItem }> {
  const element = await openPlayer(PLANETS, {
    pnpDocument: supports && pnpDocument(supports),
  });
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
  const { element, item } = await firstItemShown(activated("line-reader"));
  expect([...item.supports.names]).toEqual(["line-reader"]);
  expect(toggles(element)).toEqual({ "line-reader": true });
});

/** player/accessibility#Support offered as an option */
test("a support the PNP document offers as an option is off when the attempt loads, and the candidate turns it on", async () => {
  const { element, item } = await firstItemShown(
    "<line-reader/><activate-as-option-set><line-reader/></activate-as-option-set>",
  );
  expect([...item.supports.names]).toEqual([]);
  expect(toggles(element)).toEqual({ "line-reader": false });
  const toggle = await whenShown(element, '[part="toggle"]');
  await userEvent.click(toggle);
  await expect.poll(() => [...item.supports.names]).toEqual(["line-reader"]);
  expect(toggles(element)).toEqual({ "line-reader": true });
  expect(toggle.getAttribute("aria-pressed")).toBe("true");
});

/** What the device keeps of the attempt opened last. */
function kept(): string | null {
  return localStorage.getItem("provatia-kept");
}

/** The size of the text of `item`, and the colours of the player around it. */
function lookOf(element: ProvatiaPlayer, item: Element): string[] {
  const { backgroundColor, color } = getComputedStyle(element);
  return [getComputedStyle(item).fontSize, color, backgroundColor];
}

/** player/accessibility#Size and colours chosen */
test("the size and the colours a candidate chooses show in the question, with the control still open", async () => {
  const { element, item } = await firstItemShown(
    "<text-appearance/><activate-as-option-set><text-appearance/></activate-as-option-set>",
  );
  await chooseDisplay(element, "150%", "Yellow on blue");
  await expect
    .poll(() => lookOf(element, item))
    .toEqual(["24px", "rgb(251, 235, 91)", "rgb(0, 0, 128)"]);
  expect(getComputedStyle(item).color).toBe("rgb(251, 235, 91)");
  expect((await whenShown(element, '[part="panel"]')).matches(":modal")).toBe(
    true,
  );
});

/** player/accessibility#Support turned off again */
test("the size and the colours without a support leave the item and the player around it as they were", async () => {
  const { element, item } = await firstItemShown(
    "<text-appearance><font-size>18</font-size><background-color>#000000</background-color></text-appearance><activate-as-option-set><text-appearance/></activate-as-option-set>",
  );
  const before = lookOf(element, item);
  await chooseDisplay(element, "150%", "Your colours");
  await expect
    .poll(() => lookOf(element, item))
    .toEqual(["24px", expect.anything(), "rgb(0, 0, 0)"]);
  await chooseDisplay(element, "100%", "Standard");
  await expect.poll(() => lookOf(element, item)).toEqual(before);
});

/** Presses the toggle of `support` in `element`, once it is shown. */
async function press(element: ProvatiaPlayer, support: string): Promise<void> {
  await expect.poll(() => Object.keys(toggles(element))).toContain(support);
  const toggle = [
    ...(element.shadowRoot?.querySelectorAll("provatia-support-toggle") ?? []),
  ].find((shown) => shown.support === support);
  toggle?.shadowRoot?.querySelector("button")?.click();
}

/**
 * player/accessibility#Supports over a reload
 * player/accessibility#Supports of an attempt that ended
 */
test("what a candidate turned on and chose stays so on the device until the attempt ends", async () => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS, {
    pnpDocument: pnpDocument(
      "<high-contrast/><text-appearance/><line-reader/><activate-at-initialization-set><high-contrast/></activate-at-initialization-set><activate-as-option-set><text-appearance/><line-reader/></activate-as-option-set>",
    ),
  });
  const first = placePlayer(candidateSessionToken);
  await press(first, "line-reader");
  await chooseDisplay(first, "150%", "Black on cream");
  await expect
    .poll(() => getComputedStyle(first).backgroundColor)
    .toBe("rgb(255, 250, 205)");
  first.remove();

  const second = placePlayer(candidateSessionToken);
  await whenShown(second, "[data-choice-identifier]");
  expect(toggles(second)).toEqual({ "line-reader": true });
  const item = await whenShown(second, "provatia-item");
  await expect
    .poll(() => lookOf(second, item))
    .toEqual(["24px", "rgb(0, 0, 0)", "rgb(255, 250, 205)"]);
  expect(kept()).not.toBeNull();
  await endTest(second);
  await expect.poll(kept).toBeNull();
  await press(second, "line-reader");
  await expect.poll(() => toggles(second)).toEqual({ "line-reader": false });
  await chooseDisplay(second, "Standard");
  expect(kept()).toBeNull();
});

/** player/accessibility#Supports at a shared computer */
test("another attempt opened on the device leaves nothing there of what the candidate before turned on", async () => {
  const offered = {
    pnpDocument: pnpDocument(
      "<line-reader/><activate-as-option-set><line-reader/></activate-as-option-set>",
    ),
  };
  const first = await openPlayer(PLANETS, offered);
  await press(first, "line-reader");
  await expect.poll(kept).toContain("line-reader");
  first.remove();

  const second = await openPlayer(PLANETS, offered);
  await whenShown(second, "[data-choice-identifier]");
  expect(kept()).toBeNull();
  expect(toggles(second)).toEqual({ "line-reader": false });
});

/** player/accessibility#Prohibited support */
/** player/accessibility#Spell checking prohibited */
test.for([
  [
    "spoken",
    "<spoken><reading-type>computer-read-aloud</reading-type><link-indication>none</link-indication><typing-echo>none</typing-echo></spoken>",
  ],
  ["spell-checker-on-screen", "<spell-checker-on-screen/>"],
] as const)(
  "the support %s, which the PNP document both offers and prohibits, is neither on nor offered",
  async ([support, parameters]) => {
    const { element, item } = await firstItemShown(
      `${parameters}<activate-as-option-set><${support}/></activate-as-option-set><prohibit-set><${support}/></prohibit-set>`,
    );
    expect([...item.supports.names]).toEqual([]);
    expect(toggles(element)).toEqual({});
  },
);

/** player/accessibility#Support assigned in no support set */
/** player/accessibility#Support not mentioned */
test("the choices of the first item are masked for a candidate whose PNP document holds answer masking and no support set, who may turn that support off, and no other is offered", async () => {
  const { element } = await firstItemShown("<answer-masking/>");
  const masked = () =>
    allThroughShadowRoots(element.shadowRoot ?? element, "[data-reveal]")
      .length;
  expect(masked()).toBeGreaterThan(1);
  expect(toggles(element)).toEqual({ "answer-masking": true });
  await userEvent.click(await whenShown(element, '[part="toggle"]'));
  await expect.poll(masked).toBe(0);
});

/** player/accessibility#Spoken through the screen reader */
test("a player whose PNP document activates spoken with no reading type offers no read-aloud control and speaks nothing, and lets the candidate have recordings start again", async () => {
  const speaking = vi.spyOn(speechSynthesis, "speak");
  onTestFinished(() => speaking.mockRestore());
  const { element, item } = await firstItemShown(
    activated(
      "spoken",
      "<spoken><reading-type/><link-indication>none</link-indication><typing-echo>none</typing-echo></spoken>",
    ),
  );
  expect(toggles(element)).toEqual({ "screen-reader": true });
  expect(item.shadowRoot?.querySelector('[part="read-aloud"]')).toBeNull();
  await userEvent.click(item);
  expect(speaking).not.toHaveBeenCalled();
  await userEvent.click(await whenShown(element, '[part="toggle"]'));
  await expect.poll(() => [...item.supports.names]).toEqual([]);
  expect(toggles(element)).toEqual({ "screen-reader": false });
});

/** player/accessibility#Screen reader offered as an option */
test("a candidate who is offered a screen reader's support turns it on by a toggle that says what it does", async () => {
  const { element, item } = await firstItemShown(
    "<activate-as-option-set><spoken/></activate-as-option-set>",
  );
  expect(toggles(element)).toEqual({ "screen-reader": false });
  expect([...item.supports.names]).toEqual([]);
  const toggle = await whenShown(element, '[part="toggle"]');
  expect(toggle.textContent.trim()).toBe("Start recordings myself");
  await userEvent.click(toggle);
  await expect.poll(() => [...item.supports.names]).toEqual(["spoken"]);
  expect(toggles(element)).toEqual({ "screen-reader": true });
});

test("a player whose PNP document offers reading aloud by the computer offers it, and the item is read aloud once it is on", async () => {
  const { element, item } = await firstItemShown(
    "<spoken><reading-type>computer-read-aloud</reading-type><link-indication>none</link-indication><typing-echo>none</typing-echo></spoken><activate-as-option-set><spoken/></activate-as-option-set>",
  );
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
  onTestFinished(() => speaking.mockRestore());
  const readAloud = item.shadowRoot?.querySelector<HTMLElement>(
    '[part="read-aloud"]',
  );
  if (readAloud == null) {
    throw new Error("the item shows no read-aloud control");
  }
  await userEvent.click(readAloud);
  await expect.poll(() => spoken.length).toBeGreaterThan(0);
});

/** player/accessibility#High-contrast theme */
test("the first question is in the high-contrast variant from the first frame that shows it", async () => {
  const element = await openPlayer(PLANETS, {
    pnpDocument: pnpDocument(activated("high-contrast")),
  });
  const choices = () =>
    allThroughShadowRoots(
      element.shadowRoot ?? element,
      "[data-choice-identifier]",
    );
  expect(choices()).toEqual([]);
  while (choices().length === 0) {
    await new Promise(requestAnimationFrame);
  }
  expect(element.getAttribute("data-provatia-variant")).toBe("high-contrast");
});

/** player/accessibility#High-contrast theme */
test.each(["the page", "a shadow root of the page"])(
  "a player in %s whose PNP document activates high contrast renders every component with the high-contrast variant's token values",
  async (place) => {
    const holder = document.createElement("div");
    const probe = document.createElement("div");
    probe.setAttribute("data-provatia-variant", "high-contrast");
    document.body.append(holder, probe);
    onTestFinished(() => {
      holder.remove();
      probe.remove();
    });
    const { candidateSessionToken } = await startAttemptOf(PLANETS, {
      pnpDocument: pnpDocument(activated("high-contrast")),
    });
    const element = placePlayer(
      candidateSessionToken,
      place === "the page" ? holder : holder.attachShadow({ mode: "open" }),
    );
    await whenShown(element, "[data-choice-identifier]");
    await whenShown(element, '[part="next"]');
    const components = [
      element,
      ...allThroughShadowRoots(element.shadowRoot ?? element, "*").filter(
        (shown) => shown.localName.startsWith("provatia-"),
      ),
    ];
    expect(components.length).toBeGreaterThan(5);
    const valuesAt = (at: Element) =>
      SEMANTIC_TOKENS.map((name) =>
        getComputedStyle(at).getPropertyValue(name),
      );
    const ofVariant = valuesAt(probe);
    expect(ofVariant).not.toEqual(valuesAt(document.body));
    for (const component of components) {
      expect([component.localName, valuesAt(component)]).toEqual([
        component.localName,
        ofVariant,
      ]);
    }
  },
);

/** player/accessibility#Attempt without a PNP document */
test("an attempt without a PNP document turns on and offers no support, but highlighting", async () => {
  const { element, item } = await firstItemShown();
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
