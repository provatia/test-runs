/**
 * A button that takes one step of several, such as to the next page of a
 * list. Where there is no further step it stays focusable and does
 * nothing: a disabled button would lose the focus at the press that takes
 * the last step.
 */
import type { ReactNode } from "react";

/** A step button, which takes no step while `onPress` is `undefined`. */
export function StepButton({
  children,
  label,
  onPress,
}: {
  readonly children: ReactNode;
  /**
   * The accessible name, where it names more than what is shown, which a
   * pointer that rests on the button shows too.
   */
  readonly label?: string;
  readonly onPress: (() => void) | undefined;
}): ReactNode {
  return (
    <button
      className="provatia-button"
      type="button"
      aria-label={label}
      title={label}
      aria-disabled={onPress === undefined ? true : undefined}
      onClick={() => {
        onPress?.();
      }}
    >
      {children}
    </button>
  );
}
