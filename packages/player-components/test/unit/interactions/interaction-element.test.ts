import type { ResponseId } from "@provatia/kernel-client";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import { accessibleNodes } from "../../accessibility-tree.ts";
import { bodyRoot, partOf, placeInteraction } from "../../placed-item.ts";

/** The identifier of the response the interactions are bound to. */
const RESPONSE = "RESPONSE" as ResponseId;

/**
 * A choice interaction of three planets that asks for two, bound to
 * `RESPONSE`, carrying `attributes`.
 */
function giants(attributes = ""): string {
  return itemMarkup(
    `<qti-choice-interaction response-identifier="RESPONSE" min-choices="2" max-choices="0"${attributes}><qti-prompt>Which planets are gas giants?</qti-prompt><qti-simple-choice identifier="Jupiter">Jupiter</qti-simple-choice><qti-simple-choice identifier="Mars">Mars</qti-simple-choice><qti-simple-choice identifier="Saturn">Saturn</qti-simple-choice></qti-choice-interaction>`,
    '<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="identifier"/>',
  );
}

/** The text of the messages the interaction `component` shows, by line. */
function messagesOf(component: HTMLElement): string[] {
  return [...component.querySelectorAll('[slot="messages"] > span')].map(
    (message) => message.textContent,
  );
}

/**
 * player/shell#Author's message for a broken constraint
 */
test("the message the interaction declares for a constraint the kernel names is shown beside it, describes it, and goes once the candidate changes the response", async () => {
  const { item, component } = await placeInteraction(
    giants(' data-min-selections-message="Choose two answers"'),
    "provatia-choice-interaction",
    { responses: { [RESPONSE]: { list: { identifier: ["Jupiter"] } } } },
  );
  item.brokenConstraints = { [RESPONSE]: ["min_choices"] };
  await item.updateComplete;
  expect(messagesOf(component)).toEqual(["Choose two answers"]);
  expect(await accessibleNodes()).toContainEqual({
    role: "group",
    name: "Which planets are gas giants?",
    description: "Choose two answers",
  });
  const message = component.querySelector('[slot="messages"]');
  const saturn = partOf(
    component,
    '[data-choice-identifier="Saturn"]',
    "choice Saturn",
  );
  expect(message?.getBoundingClientRect().top).toBeGreaterThan(
    saturn.getBoundingClientRect().bottom,
  );
  await userEvent.click(saturn);
  await component.updateComplete;
  expect(messagesOf(component)).toEqual([]);
  expect(await accessibleNodes()).toContainEqual({
    role: "group",
    name: "Which planets are gas giants?",
    description: "",
  });
});

test("the kernel's list given again keeps hidden the messages the candidate's change hid", async () => {
  const { item, component } = await placeInteraction(
    giants(),
    "provatia-choice-interaction",
  );
  const broken = { [RESPONSE]: ["min_choices"] } as const;
  item.brokenConstraints = broken;
  await item.updateComplete;
  expect(messagesOf(component)).toEqual([
    ENGLISH.strings.constraints.min_choices,
  ]);
  await userEvent.click(
    partOf(component, '[data-choice-identifier="Mars"]', "choice Mars"),
  );
  item.responses = { [RESPONSE]: { list: { identifier: ["Mars"] } } };
  await item.updateComplete;
  expect(messagesOf(component)).toEqual([]);
});

test("a constraint the interaction declares no message for shows the locale's, in the locale's language", async () => {
  const { item } = await placeInteraction(
    giants(),
    "provatia-choice-interaction",
  );
  item.locale = INDONESIAN;
  item.brokenConstraints = { [RESPONSE]: ["min_choices", "match_min"] };
  await item.updateComplete;
  // Another locale renders the item again, with a component of its own.
  const messages = [
    ...bodyRoot(item).querySelectorAll<HTMLElement>(
      'provatia-choice-interaction > [slot="messages"] > span',
    ),
  ];
  expect(
    messages.map((message) => [message.textContent, message.lang]),
  ).toEqual([
    [INDONESIAN.strings.constraints.min_choices, "id"],
    [INDONESIAN.strings.constraints.match_min, "id"],
  ]);
});
