/**
 * The focus once the control that had it is gone: on the heading of the screen
 * shown, or on what has come in the place of the control, from where a screen
 * reader reads on.
 */
import { moveFocus } from "@provatia/tokens/presses";

/** Whether the page has shown another screen than the one it loaded with. */
let moved = false;

/**
 * Whether the page has shown another screen than the one it loaded with: a
 * screen moved to takes the focus, and the first one leaves it where the
 * browser puts it, at the start of the page.
 */
export function hasMoved(): boolean {
  return moved;
}

/**
 * Counts the screen shown next as moved to, though its path is the same:
 * what a staff member pressed went with the screen before.
 */
export function moveOn(): void {
  moved = true;
}

/**
 * Gives the focus to the heading of the screen shown, or of the one that takes
 * its place, or of the dialog open over it, for an operation that takes the
 * control that had it from the screen. With `preventScroll`, what is shown
 * stays, as of a long list of which a row was changed.
 */
export function focusHeading(options: FocusOptions = {}): void {
  moveOn();
  moveFocus(() => {
    document
      .querySelector<HTMLElement>(
        document.querySelector("dialog:modal") === null
          ? "main h1"
          : "dialog:modal h2",
      )
      ?.focus(options);
  });
}

/**
 * Called as an operation starts: the function returned gives the focus to the
 * heading once the operation has answered, unless the staff member has gone on
 * to something else meanwhile, such as a field they type in.
 */
export function headingAfter(): (options?: FocusOptions) => void {
  const { activeElement: held } = document;
  return (options) => {
    if ([held, document.body].some((each) => each === document.activeElement)) {
      focusHeading(options);
    }
  };
}

/**
 * The `ref` of an element that hands the focus on as it goes with the control
 * within it that has it: to what comes to stand in its place, next to the
 * element before it, or first of its parent's.
 */
export function handOver(held: HTMLElement | null): () => void {
  return () => {
    if (held?.contains(document.activeElement) !== true) {
      return;
    }
    const { parentElement: place, previousElementSibling: before } = held;
    queueMicrotask(() => {
      const next =
        before === null ? place?.firstElementChild : before.nextElementSibling;
      if (
        next instanceof HTMLElement &&
        document.activeElement === document.body
      ) {
        if (next.tabIndex < 0) {
          // It is no control, and takes the focus from a script alone.
          next.tabIndex = -1;
        }
        next.focus({ preventScroll: true });
      }
    });
  };
}
