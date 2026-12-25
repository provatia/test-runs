/**
 * The buttons that add to a list which takes only so many. Of a list that is
 * full they stay focusable and add nothing, and what stands beside them says
 * how many there may be: a disabled button would lose the focus at the press
 * that adds the last, and say nothing.
 */
import "./add-buttons.css";
import { type ReactNode, useId } from "react";

import { type ButtonVariant, pressedOnce } from "../components/button.tsx";

/** The buttons that add to a list. */
export function AddButtons({
  full,
  variant = "text",
  isDisabled = false,
  buttons,
}: {
  /** How many there may be, as a sentence, once there are as many. */
  readonly full: string | undefined;
  readonly variant?: ButtonVariant;
  /** Whether nothing can be added yet, for another reason. */
  readonly isDisabled?: boolean;
  /** What each shows and adds. */
  readonly buttons: readonly {
    readonly label: string;
    readonly onPress: () => void;
  }[];
}): ReactNode {
  const id = useId();
  const isFull = full !== undefined;
  return (
    <div className="staff-adding" data-stays-open={isFull || undefined}>
      {buttons.map(({ label, onPress }) => (
        <button
          key={label}
          className="provatia-button"
          data-variant={variant}
          type="button"
          disabled={isDisabled}
          aria-disabled={isFull || undefined}
          aria-describedby={isFull ? id : undefined}
          onKeyDown={pressedOnce}
          onClick={isFull ? undefined : onPress}
        >
          {label}
        </button>
      ))}
      <span id={id} role="status" className="provatia-field-description">
        {full}
      </span>
    </div>
  );
}
