/** An icon, beside words or in a control whose name says what it does. */
import type { ReactNode } from "react";

/** The icon that `path`, of `@provatia/tokens/icons`, draws. */
export function Icon({ path }: { readonly path: string }): ReactNode {
  return (
    <svg className="provatia-icon" viewBox="0 0 20 20" aria-hidden="true">
      <path d={path} />
    </svg>
  );
}
