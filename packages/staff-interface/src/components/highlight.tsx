/**
 * The highlighter of the staff interface, over the words that say what needs
 * someone now. A screen on which nothing does shows none.
 */
import type { ReactNode } from "react";

/** The words `children`, highlighted. */
export function Highlight({
  children,
}: {
  readonly children: ReactNode;
}): ReactNode {
  return <mark className="provatia-highlight">{children}</mark>;
}
