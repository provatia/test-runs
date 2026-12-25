import { activate, MODALITIES } from "@provatia/player-testing/modalities";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { ResponseChangedEvent, SubmitItemEvent } from "../../../src/index.ts";
import { partOf, placeInteraction } from "../../placed-item.ts";

/** An item with an end-attempt interaction, named by `title` if given. */
function hint(title?: string): string {
  const named = title === undefined ? "" : ` title="${title}"`;
  return itemMarkup(
    `<p>Which planet is red? <qti-end-attempt-interaction response-identifier="HINT"${named}/></p>`,
    '<qti-response-declaration identifier="HINT" cardinality="single" base-type="boolean"/>',
  );
}

/**
 * player/rendering#End attempt
 */
test("activating an end-attempt interaction asks the host to submit the item through its response, and reports no response of its own", async () => {
  const { item } = await placeInteraction(
    hint("Hint"),
    "provatia-end-attempt-interaction",
  );
  const events: string[] = [];
  item.addEventListener(ResponseChangedEvent.type, (event) => {
    events.push(`${event.identifier} ${JSON.stringify(event.value)}`);
  });
  item.addEventListener(SubmitItemEvent.type, (event) => {
    events.push(`submit through ${event.interaction ?? "nothing"}`);
  });
  await userEvent.click(page.getByRole("button", { name: "Hint" }));
  expect(events).toEqual(["submit through HINT"]);
});

/** player/rendering#End attempt pressed twice */
test("two presses at once, of a key or of the pointer, ask for one submission", async () => {
  const { item, component } = await placeInteraction(
    hint("Hint"),
    "provatia-end-attempt-interaction",
  );
  let submissions = 0;
  item.addEventListener(SubmitItemEvent.type, () => {
    submissions += 1;
  });
  const button = partOf(component, "button", "button");
  button.focus();
  await userEvent.keyboard("{Enter}{Enter}");
  expect(submissions).toBe(1);
  await userEvent.dblClick(button);
  expect(submissions).toBe(2);
});

test("read-only, the button refuses the pointer, touch, and the keyboard, recording nothing and asking for no submission", async () => {
  const { item, component, reported } = await placeInteraction(
    hint("Hint"),
    "provatia-end-attempt-interaction",
    { readOnly: true },
  );
  let submissions = 0;
  item.addEventListener(SubmitItemEvent.type, () => {
    submissions += 1;
  });
  const button = partOf(component, "button", "button");
  for (const modality of MODALITIES) {
    await activate(button, modality);
  }
  expect(component.shadowRoot?.activeElement).toBe(button);
  expect(component.response).toBeUndefined();
  expect(reported).toEqual(new Map());
  expect(submissions).toBe(0);
  expect(button.getAttribute("aria-disabled")).toBe("true");
});

test("an end-attempt interaction without a title is named by the locale", async () => {
  await placeInteraction(hint(), "provatia-end-attempt-interaction");
  await expect
    .element(page.getByRole("button", { name: "Submit this answer" }))
    .toHaveAttribute("lang", "en");
});
