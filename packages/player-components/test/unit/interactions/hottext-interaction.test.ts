import { focusedElement } from "@provatia/browser-testing/shadow-roots";
import type { QtiValue } from "@provatia/kernel-client";
import { activate, MODALITIES } from "@provatia/player-testing/modalities";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { accessibleNodes, hostReadOnly } from "../../accessibility-tree.ts";
import { placeInteraction, type Placement } from "../../placed-item.ts";

/** A hottext interaction of `maxChoices` bound to `cardinality`. */
function passage(cardinality: string, maxChoices: number): string {
  return itemMarkup(
    `<qti-hottext-interaction response-identifier="RESPONSE" max-choices="${String(maxChoices)}"><qti-prompt>Select the words.</qti-prompt><p>Mars takes 687 days to complete one <qti-hottext identifier="W2" aria-label="the word orbit">orbit</qti-hottext> of the <qti-hottext identifier="W1">Sun</qti-hottext>, and its <qti-hottext identifier="W3">moons</qti-hottext> are small.</p></qti-hottext-interaction>`,
    `<qti-response-declaration identifier="RESPONSE" cardinality="${cardinality}" base-type="identifier"/>`,
  );
}

/**
 * The hottexts the interaction of `markup` shows, by identifier, placed as
 * `shown` asks.
 */
async function placeHottexts(markup: string, shown?: Placement) {
  const placed = await placeInteraction(
    markup,
    "provatia-hottext-interaction",
    shown,
  );
  const hottext = (identifier: string) => {
    const found = placed.component.querySelector<HTMLElement>(
      `[data-choice-identifier="${identifier}"]`,
    );
    if (found === null) {
      throw new Error(`the passage shows no hottext ${identifier}`);
    }
    return found;
  };
  return { ...placed, hottext };
}

/**
 * player/rendering#Hottext
 */
test("selecting a hottext records it, and the hottexts are radio buttons of a group whose focus the arrow keys move", async () => {
  const { component, hottext, reported } = await placeHottexts(
    passage("single", 1),
  );
  expect(await accessibleNodes()).toContainEqual(
    expect.objectContaining({ role: "radiogroup" }),
  );
  expect(hottext("W2").getAttribute("aria-label")).toBe("the word orbit");
  await userEvent.click(hottext("W2"));
  expect(reported.get("RESPONSE")).toEqual({ base: { identifier: "W2" } });
  await component.updateComplete;
  expect(
    ["W2", "W1", "W3"].map((identifier) => [
      hottext(identifier).getAttribute("role"),
      hottext(identifier).getAttribute("aria-checked"),
      hottext(identifier).tabIndex,
    ]),
  ).toEqual([
    ["radio", "true", 0],
    ["radio", "false", -1],
    ["radio", "false", -1],
  ]);
  hottext("W2").focus();
  await userEvent.keyboard("{ArrowRight}");
  expect(reported.get("RESPONSE")).toEqual({ base: { identifier: "W1" } });
  expect(focusedElement()).toBe(hottext("W1"));
});

test("a selected hottext is underlined by a solid, wider line, and an unselected one by a dotted line", async () => {
  const { component, hottext } = await placeHottexts(passage("single", 1));
  await userEvent.click(hottext("W2"));
  await component.updateComplete;
  const underline = (identifier: string) => {
    const style = getComputedStyle(hottext(identifier));
    return [
      style.borderBlockEndStyle,
      Number.parseFloat(style.borderBlockEndWidth),
    ];
  };
  const [selectedStyle, selectedWidth] = underline("W2");
  const [unselectedStyle, unselectedWidth] = underline("W1");
  expect([selectedStyle, unselectedStyle]).toEqual(["solid", "dotted"]);
  expect(selectedWidth).toBeGreaterThan(unselectedWidth as number);
});

/** player/rendering#One choice replaced */
test("one hottext of a response that may hold several is a radio button, which the next one replaces", async () => {
  const { hottext, reported } = await placeHottexts(passage("multiple", 1));
  await userEvent.click(hottext("W1"));
  expect(hottext("W1").getAttribute("role")).toBe("radio");
  await userEvent.click(hottext("W3"));
  expect(reported.get("RESPONSE")).toEqual({ list: { identifier: ["W3"] } });
});

test("with several to select, each hottext is a checkbox, which the arrow keys leave alone, and once max-choices are selected the others refuse activation", async () => {
  const { item, hottext, reported } = await placeHottexts(
    passage("multiple", 2),
  );
  const recorded: Record<string, QtiValue> = {
    RESPONSE: { list: { identifier: ["W1", "W3"] } },
  };
  item.responses = recorded;
  await item.updateComplete;
  expect(hottext("W2").getAttribute("role")).toBe("checkbox");
  expect(hottext("W2").getAttribute("aria-disabled")).toBe("true");
  expect(hottext("W2").tabIndex).toBe(0);
  hottext("W2").click();
  expect(reported.has("RESPONSE")).toBe(false);
  hottext("W1").focus();
  await userEvent.keyboard("{ArrowRight}");
  expect(focusedElement()).toBe(hottext("W1"));
  expect(reported.has("RESPONSE")).toBe(false);
  // One press, however long the key is held.
  await userEvent.keyboard("{ >3/}");
  expect(reported.get("RESPONSE")).toEqual({ list: { identifier: ["W3"] } });
});

/**
 * player/accessibility#Space bar held on a hottext
 */
test("a hottext chosen by the space bar stays so while the key is held", async () => {
  const { hottext, reported } = await placeHottexts(passage("multiple", 0));
  hottext("W1").focus();
  await userEvent.keyboard("[Space>4/]");
  expect(reported.get("RESPONSE")).toEqual({ list: { identifier: ["W1"] } });
});

test("read-only, checkbox hottexts refuse the pointer, touch, and the keyboard without a word of the maximum, keep the response, and are marked aria-readonly and aria-disabled", async () => {
  const responses = { RESPONSE: { list: { identifier: ["W1", "W3"] } } };
  const { component, hottext, reported } = await placeHottexts(
    passage("multiple", 2),
    { responses, readOnly: true },
  );
  for (const modality of MODALITIES) {
    for (const identifier of ["W2", "W1"]) {
      await activate(hottext(identifier), modality);
    }
  }
  expect(component.querySelector('[slot="messages"] > span')).toBeNull();
  expect(component.response).toEqual(responses.RESPONSE);
  expect(reported).toEqual(new Map());
  expect(
    ["W2", "W1", "W3"].map((identifier) => [
      hottext(identifier).getAttribute("aria-checked"),
      hottext(identifier).getAttribute("aria-readonly"),
      hottext(identifier).getAttribute("aria-disabled"),
    ]),
  ).toEqual([
    ["false", "true", "true"],
    ["true", "true", "true"],
    ["true", "true", "true"],
  ]);
});

test("read-only, radio hottexts refuse the pointer, touch, and the keyboard, whose arrow keys move only the focus, are marked aria-disabled, and their group is read-only", async () => {
  const responses = { RESPONSE: { base: { identifier: "W2" } } };
  const { component, hottext, reported } = await placeHottexts(
    passage("single", 1),
    { responses, readOnly: true },
  );
  for (const modality of MODALITIES) {
    await activate(hottext("W3"), modality);
  }
  expect(focusedElement()).toBe(hottext("W3"));
  expect(component.response).toEqual(responses.RESPONSE);
  expect(reported).toEqual(new Map());
  expect(hottext("W2").getAttribute("aria-checked")).toBe("true");
  expect(hostReadOnly(component)).toBe("true");
  expect(hottext("W2").getAttribute("aria-disabled")).toBe("true");
});

test("in an interaction of the class qti-unselected-hidden, a hottext shows nothing until selected", async () => {
  const { hottext } = await placeHottexts(
    passage("single", 1).replace(
      "<qti-hottext-interaction ",
      '<qti-hottext-interaction class="qti-unselected-hidden" ',
    ),
  );
  expect(getComputedStyle(hottext("W1")).borderBottomColor).toBe(
    "rgba(0, 0, 0, 0)",
  );
  await userEvent.click(hottext("W1"));
  expect(getComputedStyle(hottext("W1")).borderBottomColor).not.toBe(
    "rgba(0, 0, 0, 0)",
  );
});
