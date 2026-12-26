import { allThroughShadowRoots } from "@provatia/browser-testing/shadow-roots";
import "@provatia/tokens/tokens.css";
import { expect, test, vi } from "vitest";

import { SHELL_STORIES } from "../../shell-stories.ts";

/** The buttons on the page that a candidate can press. */
function buttons(): Element[] {
  return allThroughShadowRoots(document.body, "button").filter(
    (button) =>
      !button.matches(':disabled, [aria-disabled="true"]') &&
      button.checkVisibility({ visibilityProperty: true }),
  );
}

/** What stands on top at the point `x`, `y`, within the shadow roots there. */
function topmostAt(x: number, y: number): Element {
  let root: DocumentOrShadowRoot = document;
  for (;;) {
    const topmost = root.elementFromPoint(x, y) ?? document.body;
    if (topmost.shadowRoot === null || topmost.shadowRoot === root) {
      return topmost;
    }
    root = topmost.shadowRoot;
  }
}

/**
 * Presses what stands at the middle of `place`, as the click of a double click
 * that the browser counts as `detail`; whether the page took it.
 */
function press(place: DOMRect, detail: number): boolean {
  const clientX = place.x + place.width / 2;
  const clientY = place.y + place.height / 2;
  return topmostAt(clientX, clientY).dispatchEvent(
    new PointerEvent("click", {
      bubbles: true,
      cancelable: true,
      composed: true,
      clientX,
      clientY,
      detail,
      pointerType: "mouse",
    }),
  );
}

/**
 * player/accessibility#Question opened by a double click
 * player/accessibility#Next question opened by a double click
 * player/accessibility#Question flagged by a double click
 */
test.for(SHELL_STORIES)(
  "$name takes the second press of a double click on nothing that asks the host for something",
  async ({ show }) => {
    const dispatched = vi.spyOn(EventTarget.prototype, "dispatchEvent");
    const taken: string[] = [];
    for (let index = 0, count = 1; index < count; index += 1) {
      const shown = await show();
      const pressed = buttons();
      count = pressed.length;
      const button = pressed[index];
      if (button !== undefined) {
        button.scrollIntoView({ block: "center" });
        const place = button.getBoundingClientRect();
        dispatched.mockClear();
        press(place, 1);
        const asked = dispatched.mock.calls
          .map(([{ type }]) => type)
          // The same comment is saved again, which changes nothing.
          .filter((type) => /^provatia-(?!save-comment)/.test(type));
        if (press(place, 2) && asked.length > 0) {
          taken.push(`${button.textContent.trim()}: ${asked.join(", ")}`);
        }
        // What the press opens, such as a dialog, opens before it is gone.
        await new Promise((opened) => setTimeout(opened));
      }
      shown.remove();
    }
    dispatched.mockRestore();
    expect(taken).toEqual([]);
  },
);
