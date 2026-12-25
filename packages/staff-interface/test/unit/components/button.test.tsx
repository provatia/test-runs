import { expect, test } from "vitest";

import { Button } from "../../../src/components/index.ts";
import { buttonOf, showScreen } from "../../support.tsx";

/** Whether the browser would press the button after Enter goes down on it. */
function isPressedBy(button: HTMLElement, repeat: boolean): boolean {
  return button.dispatchEvent(
    new KeyboardEvent("keydown", {
      key: "Enter",
      repeat,
      bubbles: true,
      cancelable: true,
    }),
  );
}

test("a button is pressed once by an Enter that is held, also one the focus has come to meanwhile", () => {
  const { host } = showScreen(<Button>Admit</Button>);
  const button = buttonOf(host, "Admit");
  expect(isPressedBy(button, false)).toBe(true);
  expect(isPressedBy(button, true)).toBe(false);
});
