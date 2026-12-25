/**
 * How long two presses that belong together may be apart, and the second of
 * two that comes to what the page has just given the focus.
 *
 * @packageDocumentation
 */

/**
 * The longest time between the two presses of a double click, in milliseconds,
 * which Windows has by default (Microsoft, `SetDoubleClickTime`:
 * https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setdoubleclicktime).
 * A press within it on what has just come to stand there may be meant for what
 * stood there before.
 *
 * @example
 * ```ts
 * import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";
 *
 * const shownAt = performance.now();
 * document.body.addEventListener("click", (event) => {
 *   if (event.timeStamp - shownAt <= DOUBLE_CLICK_MILLISECONDS) {
 *     event.preventDefault();
 *   }
 * });
 * ```
 */
export const DOUBLE_CLICK_MILLISECONDS = 500;

/** What has the focus, within the shadow roots that hold it. */
function focusedElement(): Element | null {
  let focused = document.activeElement;
  while (focused?.shadowRoot?.activeElement) {
    focused = focused.shadowRoot.activeElement;
  }
  // The body stands for nothing, and is around whatever is focused next.
  return focused === document.body ? null : focused;
}

/**
 * Moves the focus by `move`, as the page does by itself, and leaves out Enter
 * and the space bar on what has it then, as the second of two presses, for
 * {@link DOUBLE_CLICK_MILLISECONDS} and while a key held down repeats. Any
 * other key pressed there ends that. It is for where that press would do what
 * has no way back, or answer what nobody has read: who knows a menu presses
 * its first entry at once.
 *
 * @example
 * ```ts
 * import { moveFocus } from "@provatia/tokens/presses";
 *
 * const dialog = document.querySelector("dialog");
 * moveFocus(() => {
 *   dialog?.close();
 * });
 * ```
 */
export function moveFocus(move: () => void): void {
  move();
  const focused = focusedElement();
  const movedAt = performance.now();
  // By when the key was pressed, which a busy page comes to later.
  const judge = (event: Event) => {
    const { key, repeat, timeStamp } = event as KeyboardEvent;
    if (
      (key === "Enter" || key === " ") &&
      (repeat || timeStamp - movedAt <= DOUBLE_CLICK_MILLISECONDS)
    ) {
      event.preventDefault();
      event.stopImmediatePropagation();
    } else {
      focused?.removeEventListener("keydown", judge, { capture: true });
    }
  };
  focused?.addEventListener("keydown", judge, { capture: true });
}
