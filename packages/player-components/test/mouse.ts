/** A mouse for the tests, where Playwright's is not enough or not exact. */
import { onTestFinished, vi } from "vitest";

/**
 * Presses a mouse near the corner of `element`, and leaves it pressed, as a
 * test asks that looks at a drag under way. Returns what cancels the press.
 */
export function pressMouse(element: Element): () => void {
  // No device has this pointer, so Firefox refuses to capture it.
  const capture = vi
    .spyOn(Element.prototype, "setPointerCapture")
    .mockReturnValue(undefined);
  onTestFinished(() => {
    capture.mockRestore();
  });
  const { left, top } = element.getBoundingClientRect();
  const init = {
    bubbles: true,
    pointerId: 1,
    pointerType: "mouse",
    isPrimary: true,
    clientX: left + 2,
    clientY: top + 2,
  };
  element.dispatchEvent(
    new PointerEvent("pointerdown", { ...init, buttons: 1 }),
  );
  return () => {
    element.dispatchEvent(new PointerEvent("pointercancel", init));
  };
}

/**
 * Moves `component` by less than a pixel, so that `part` of it begins at a
 * whole one, as WebKit tells where a pointer is.
 */
export function toWholePixel(component: HTMLElement, part: Element): void {
  const { x, y } = part.getBoundingClientRect();
  component.style.translate = `${String(Math.ceil(x) - x)}px ${String(Math.ceil(y) - y)}px`;
}
