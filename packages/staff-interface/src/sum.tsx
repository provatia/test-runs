/**
 * How far what is done on a long page has come, and the button that goes on
 * with it: a section with what it asks for, or the photos of a class. They
 * stay in view of who is far down on the page.
 */
import "./sum.css";
import type { ReactNode } from "react";

import { measuredAs } from "./in-place.ts";

const sumRef = measuredAs("--staff-sum");

/** The bar of `children`: what is said, in a status region, and the button. */
export function Sum({ children }: { readonly children: ReactNode }): ReactNode {
  return (
    <div ref={sumRef} className="staff-sum">
      {children}
    </div>
  );
}
