/** Presses of a key at a time the test states, however long it takes to come to them. */
import { focusedElement } from "./shadow-roots.ts";

/**
 * Presses `key` on what has the focus, as at `time` of the clock of
 * `performance.now()`, and clicks it unless the page has taken the key, as the
 * browser does with a button and the space bar on a choice. With `isHeld`, the
 * key is one held down, which the keyboard repeats.
 */
export function pressAt(
  key: "Enter" | " ",
  time: number,
  isHeld = false,
): void {
  const focused = focusedElement();
  const press = new KeyboardEvent("keydown", {
    key,
    repeat: isHeld,
    bubbles: true,
    cancelable: true,
    composed: true,
  });
  Object.defineProperty(press, "timeStamp", { value: time });
  if (focused?.dispatchEvent(press) === true) {
    (focused as HTMLElement).click();
  }
}

/** Presses Enter as {@link pressAt} does. */
export function pressEnterAt(time: number, isHeld = false): void {
  pressAt("Enter", time, isHeld);
}
