/**
 * How long two presses that belong together may be apart, and the presses that
 * come to what the page has just shown, or given the focus.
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
/** Where the last click fell, which one by a key did nowhere. */
let clickedAt = { x: Infinity, y: Infinity };
/** Whether the button or the finger last down began the second press of two. */
let isDownAgain = false;
/** Ends the judging of the keys. */
let judging = new AbortController();

/** Whether `press` came as soon after that as the second of two. */
function isSecond({ timeStamp }: Event): boolean {
  // By when it was pressed, which a busy page comes to later.
  return timeStamp - pressedAt <= DOUBLE_CLICK_MILLISECONDS;
}

/** Whether a press is as near to the last click as the second of two. */
function isNear({ clientX, clientY }: MouseEvent | Touch): boolean {
  const { x, y } = clickedAt;
  return Math.hypot(clientX - x, clientY - y) < TARGET_PIXELS;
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
  if (
    awaitsClick &&
    (detail > 1 || (isTap && isNear(click) && isSecond(click)))
  ) {
    ignore(click);
  }
  awaitsClick = false;
  clickedAt = detail === 0 ? { x: Infinity, y: Infinity } : { x, y };
}

/** Ignores `up`, a pointer that comes up, where it was ignored going down. */
function judgeUp(up: Event): void {
  if (isDownAgain) {
    ignore(up);
  }
}

/**
 * Ignores `down`, a button or a finger that goes down, where the second click
 * of two begins: a range takes the value there, and a drawing a point, before
 * the click comes. The browser gives its count to `mousedown` alone.
 */
function judgeDown(down: MouseEvent | TouchEvent): void {
  const at = "touches" in down ? down.touches[0] : down;
  isDownAgain =
    awaitsClick &&
    (down.detail > 1 || (at !== undefined && isNear(at) && isSecond(down)));
  judgeUp(down);
}

// Node.js imports the constant alone.
if (typeof window !== "undefined") {
  window.addEventListener("pointerdown", judgeDown, { capture: true });
  window.addEventListener("mousedown", judgeDown, { capture: true });
  window.addEventListener("pointerup", judgeUp, { capture: true });
  window.addEventListener("click", judgeClick, { capture: true });
}

/**
 * How `touchstart` is listened to, by which Chromium moves a range: for no
 * longer than two presses may be apart, since a page that may keep a finger
 * from scrolling scrolls late.
 */
function shortly(): AddEventListenerOptions {
  return {
    capture: true,
    passive: false,
    signal: AbortSignal.timeout(DOUBLE_CLICK_MILLISECONDS),
  };
}

/**
 * Ignores for {@link DOUBLE_CLICK_MILLISECONDS} each press on the part `part`
 * of `host`, which shows another thing by itself: whoever presses there meant
 * what it showed before.
 */
export function ignorePresses(host: Element, part: string): void {
  const judge = (press: Event) => {
    const path = press.composedPath();
    if (path.some((at) => at instanceof Element && at.part.contains(part))) {
      ignore(press);
    }
  };
  const options = shortly();
  for (const type of ["pointerdown", "touchstart", "click"]) {
    host.addEventListener(type, judge, options);
  }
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
 * second click of a double click or tap. Any key between ends that for the
 * keys, as the Tab with which the candidate comes back does.
 */
export function ignoreSecondPress(): void {
  pressedAt = performance.now();
  awaitsClick = true;
  window.addEventListener("touchstart", (touch) => judgeDown(touch), shortly());
  // What was pressed before would judge its next press by the time of this one.
  judging.abort();
  judging = new AbortController();
  const focused = focusedElement();
  const judgeKey = (event: KeyboardEvent) => {
    const { key, repeat } = event;
    const isAgain =
      (key === "Enter" || key === " ") && event.composedPath()[0] === focused;
    if (isAgain && (repeat || isSecond(event))) {
      ignore(event);
    } else {
      judging.abort();
    }
  };
  window.addEventListener("keydown", judgeKey, {
    capture: true,
    signal: judging.signal,
  });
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
