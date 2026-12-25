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
 */
export const DOUBLE_CLICK_MILLISECONDS = 500;

/**
 * How far apart, in CSS pixels, two taps are at the least that are meant for
 * two things: the smallest target that WCAG 2.2 allows, success criterion
 * 2.5.8. The second tap of a double tap falls nearer to the first.
 */
const TARGET_PIXELS = 24;

/** When {@link ignoreSecondPress} was last asked for. */
let pressedAt = 0;
/** Whether no click has come since. */
let awaitsClick = false;
/** Where the last click fell. */
let clickedAt = { x: 0, y: 0 };

/** Whether `press` came as soon after that as the second of two. */
function isSecond({ timeStamp }: Event): boolean {
  // By when it was pressed, which a busy page comes to later.
  return timeStamp - pressedAt <= DOUBLE_CLICK_MILLISECONDS;
}

/** Ignores `press`, whatever the page and the browser would do with it. */
function ignore(press: Event): void {
  press.preventDefault();
  press.stopImmediatePropagation();
}

/**
 * Ignores `click` where it is the second of two after such a press. The browser
 * counts the clicks of a mouse, within the time that the person has set. A tap
 * goes by its time and its place, since WebKit counts each as a first one where
 * nothing listens for a double click (`WebPage::commitPotentialTap`).
 */
function judgeClick(click: MouseEvent): void {
  const { detail, clientX: x, clientY: y } = click;
  const isTap =
    detail === 1 && (click as Partial<PointerEvent>).pointerType !== "mouse";
  const isNear = Math.hypot(x - clickedAt.x, y - clickedAt.y) < TARGET_PIXELS;
  if (awaitsClick && (detail > 1 || (isTap && isNear && isSecond(click)))) {
    ignore(click);
  }
  awaitsClick = false;
  clickedAt = { x, y };
}

// Node.js imports the constant alone.
if (typeof window !== "undefined") {
  window.addEventListener("click", judgeClick, { capture: true });
}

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
 * Ignores the second of two presses, once the first has changed what the next
 * would do: Enter and the space bar on what has the focus, for
 * {@link DOUBLE_CLICK_MILLISECONDS} and while a key held down repeats, and the
 * second click of a double click or tap. Any other key pressed there ends that
 * for the keys.
 */
export function ignoreSecondPress(): void {
  pressedAt = performance.now();
  awaitsClick = true;
  const focused = focusedElement();
  const judgeKey = (event: Event) => {
    const { key, repeat } = event as KeyboardEvent;
    if ((key === "Enter" || key === " ") && (repeat || isSecond(event))) {
      ignore(event);
    } else {
      focused?.removeEventListener("keydown", judgeKey, { capture: true });
    }
  };
  focused?.addEventListener("keydown", judgeKey, { capture: true });
}

/**
 * Moves the focus by `move`, as the page does by itself, and ignores the
 * second of two presses there. It is for where that press would do what has no
 * way back, or answer what nobody has read: who knows a menu presses its first
 * entry at once.
 */
export function moveFocus(move: () => void): void {
  move();
  ignoreSecondPress();
}
