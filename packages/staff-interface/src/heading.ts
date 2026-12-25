/**
 * The focus on the heading of the screen shown, where a screen reader reads on
 * once the control that had the focus is gone.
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
