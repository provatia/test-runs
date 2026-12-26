// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";

import { chromiumProtocol } from "@provatia/browser-testing/chromium-protocol";
import { ignorePresses, ignoreSecondPress } from "@provatia/tokens/presses";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { partOf, placeInteraction } from "../../placed-item.ts";

/** What takes an answer as a button or a finger goes down on it. */
const TAKEN_AT_ONCE = [
  {
    name: "slider",
    markup: itemMarkup(
      '<qti-slider-interaction response-identifier="RESPONSE" lower-bound="0" upper-bound="10"/>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>',
    ),
    surface: "input",
  },
  {
    name: "drawing",
    markup: itemMarkup(
      `<qti-drawing-interaction response-identifier="RESPONSE"><img src="/test/images/canvas.png" alt="A blank canvas" width="300" height="200"/></qti-drawing-interaction>`,
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>',
    ),
    surface: "canvas:not([aria-disabled])",
  },
] as const;

/** The mouse, and a finger. */
const HANDS = ["mouse", "finger"] as const;

/** Presses the point `at` of the page with `hand`, its press the `count`th. */
async function press(
  hand: (typeof HANDS)[number],
  at: { x: number; y: number },
  count: number,
): Promise<void> {
  const session = chromiumProtocol();
  if (hand === "mouse") {
    for (const type of ["mousePressed", "mouseReleased"] as const) {
      await session.send("Input.dispatchMouseEvent", {
        type,
        ...at,
        button: "left",
        clickCount: count,
      });
    }
    return;
  }
  await session.send("Emulation.setTouchEmulationEnabled", {
    enabled: true,
    maxTouchPoints: 1,
  });
  for (const type of ["touchStart", "touchEnd"] as const) {
    await session.send("Input.dispatchTouchEvent", {
      type,
      touchPoints: type === "touchEnd" ? [] : [at],
    });
  }
}

/**
 * The interaction of `kind`, the middle of what it is answered on, and whether
 * it was answered.
 */
async function placed({
  name,
  markup,
  surface,
}: (typeof TAKEN_AT_ONCE)[number]) {
  const { item, component, reported } = await placeInteraction(
    markup,
    `provatia-${name}-interaction`,
    { base: location.origin },
  );
  await expect
    .poll(() => component.shadowRoot?.querySelector(surface))
    .not.toBeNull();
  const { x, y, width, height } = partOf(
    component,
    surface,
    name,
  ).getBoundingClientRect();
  return {
    component,
    middle: { x: x + width / 2, y: y + height / 2 },
    answered: async () => {
      await item.readResponses();
      return reported.has("RESPONSE");
    },
  };
}

/** player/accessibility#Slider or drawing opened by a double click */
test.for(
  TAKEN_AT_ONCE.flatMap((kind) => HANDS.map((hand) => ({ ...kind, hand }))),
)(
  "a $name that comes under the second press of two by the $hand is not answered, and is by the next",
  async ({ hand, ...kind }) => {
    const { middle, answered } = await placed(kind);
    const next = document.createElement("button");
    next.style = "position: fixed; inset: 0";
    next.addEventListener("click", () => {
      next.remove();
      ignoreSecondPress();
    });
    document.body.append(next);
    onTestFinished(() => next.remove());

    await press(hand, middle, 1);
    expect(next.isConnected).toBe(false);
    await press(hand, middle, 2);
    expect(await answered()).toBe(false);

    await new Promise((passed) => setTimeout(passed, 500));
    await press(hand, middle, 1);
    expect(await answered()).toBe(true);
  },
);

test("a press in the corner of the page counts right after a key has changed what is shown", async () => {
  const button = document.createElement("button");
  const pressed = vi.fn();
  button.style = "position: fixed; inset: 0";
  button.addEventListener("click", ignoreSecondPress, { once: true });
  button.addEventListener("pointerdown", pressed);
  document.body.append(button);
  onTestFinished(() => button.remove());
  button.focus();

  await userEvent.keyboard("{Enter}");
  await press("mouse", { x: 1, y: 1 }, 1);

  expect(pressed).toHaveBeenCalledOnce();
});

/** player/shell#Press as the question changes */
test.for(
  TAKEN_AT_ONCE.flatMap((kind) => HANDS.map((hand) => ({ ...kind, hand }))),
)(
  "a $name that has just come by itself is not answered by the $hand, and is half a second later",
  async ({ hand, ...kind }) => {
    const { component, middle, answered } = await placed(kind);
    component.part.add("item");
    ignorePresses(document.body, "item");

    await press(hand, middle, 1);
    expect(await answered()).toBe(false);

    await new Promise((passed) => setTimeout(passed, 500));
    await press(hand, middle, 1);
    expect(await answered()).toBe(true);
  },
);
