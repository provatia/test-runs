/**
 * A link of the staff interface that looks like a button: the way to a
 * screen on which an operation is carried out, such as the form that
 * registers a candidate. It is a native link, which a screen reader
 * announces as one and the browser opens in a new tab when asked to.
 */
import type { MouseEventHandler, ReactNode } from "react";

import type { ButtonVariant } from "./button.tsx";

/** The properties of a button link. */
export interface ButtonLinkProps {
  /** What the link shows, its accessible name unless `label` gives one. */
  readonly children: ReactNode;
  /** The accessible name of a link that stands beside others of its text. */
  readonly label?: string;
  /** The address it leads to. */
  readonly href: string;
  /** How it looks, as a button does. */
  readonly variant?: ButtonVariant;
  /** The key that does the same, which the link shows. */
  readonly shortcut?: string;
  /** What a press does before the browser follows the link, or instead. */
  readonly onClick?: MouseEventHandler<HTMLAnchorElement>;
  /** What is done as a pointer comes onto the link, or the focus does. */
  readonly onNearing?: () => void;
}

/** A button link. */
export function ButtonLink({
  children,
  label,
  href,
  variant = "secondary",
  shortcut,
  onClick,
  onNearing,
}: ButtonLinkProps): ReactNode {
  return (
    <a
      className="provatia-button"
      data-variant={variant}
      aria-keyshortcuts={shortcut}
      href={href}
      aria-label={label}
      onClick={onClick}
      onPointerEnter={onNearing}
      onFocus={onNearing}
    >
      {children}
      {shortcut === undefined ? null : <kbd aria-hidden>{shortcut}</kbd>}
    </a>
  );
}
