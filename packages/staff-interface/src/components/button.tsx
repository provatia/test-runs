/** A button of the staff interface, a native one. */
import type { KeyboardEvent, ReactNode } from "react";

import type { Act } from "./act.ts";

/** What a button does on a screen. */
export type ButtonVariant = "primary" | "secondary" | "text";

/** The properties of a button. */
interface ButtonProps {
  /** What the button shows, its accessible name unless `label` gives one. */
  readonly children: ReactNode;
  /**
   * The accessible name of a button that stands beside others of its text,
   * such as one in each row of a list: that text and what it acts on, as
   * `Remove Moons`.
   */
  readonly label?: string;
  /** The identifier by which an address leads to it. */
  readonly id?: string;
  /**
   * `primary` for the operation the screen is for, `text` for what is seldom
   * used, and `secondary` otherwise.
   */
  readonly variant?: ButtonVariant;
  /** `submit` for the button that submits its form. */
  readonly type?: "button" | "submit";
  /** Whether the button does nothing until its operation is possible. */
  readonly isDisabled?: boolean;
  /**
   * For a button that stays pressed, such as one that limits a list: whether
   * it is.
   */
  readonly isPressed?: boolean;
  /** The key that does the same, which the button shows. */
  readonly shortcut?: string;
  /** What a press does. */
  readonly onPress?: Act;
}

/**
 * Has a button that is pressed with Enter pressed once: the browser presses it
 * again and again while the key is held, and the focus may have gone to the
 * button of the next row.
 */
export function pressedOnce(event: KeyboardEvent): void {
  if (event.key === "Enter" && event.repeat) {
    event.preventDefault();
  }
}

/** A button. */
export function Button({
  children,
  label,
  id,
  variant = "secondary",
  type = "button",
  isDisabled = false,
  isPressed,
  shortcut,
  onPress,
}: ButtonProps): ReactNode {
  return (
    <button
      id={id}
      className="provatia-button"
      data-variant={variant}
      type={type}
      disabled={isDisabled}
      aria-label={label}
      aria-pressed={isPressed}
      aria-keyshortcuts={shortcut}
      onKeyDown={pressedOnce}
      onClick={() => {
        onPress?.();
      }}
    >
      {children}
      {shortcut === undefined ? null : <kbd aria-hidden>{shortcut}</kbd>}
    </button>
  );
}
