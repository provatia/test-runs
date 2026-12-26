/**
 * The content of a screen of a staff session under its heading, which
 * titles the page and takes the focus when the screen is moved to, unless its
 * address leads to a part of it, so that a screen reader reads it as it reads
 * a page that loads.
 */
import { moveFocus } from "@provatia/tokens/presses";
import { type ReactNode, useLayoutEffect, useRef } from "react";

import { type Refusal, RefusalNotice } from "../api/refusal.tsx";
import { hasMoved } from "../heading.ts";
import { usePageTitle } from "../locales/localization.tsx";
import { Link } from "./routing.tsx";

/** The screen another is reached from. */
export interface Parent {
  readonly to: string;
  readonly title: string;
  /** What is done as it is returned to, where its address is this one's. */
  readonly onFollow?: () => void;
}

/** A screen. */
export function Page({
  title,
  heading = title,
  parent,
  lead,
  actions,
  children,
}: {
  /** What the screen is of, such as the name of a staff member. */
  readonly title: string;
  /** What the heading shows, when it is more than `title`. */
  readonly heading?: ReactNode;
  /** The screen this one is reached from, when it is not an area's own. */
  readonly parent?: Parent | undefined;
  /** What is to be known first. */
  readonly lead?: ReactNode;
  /** What is done on the screen, beside its heading. */
  readonly actions?: ReactNode;
  readonly children?: ReactNode;
}): ReactNode {
  // Two tabs may show the rooms of two examinations.
  usePageTitle(parent === undefined ? title : `${title} – ${parent.title}`);
  const shown = useRef<HTMLHeadingElement>(null);
  useLayoutEffect(() => {
    // The link that was followed from the screen may have the focus again.
    if (hasMoved() && !document.activeElement?.matches("main *")) {
      // An address may lead to a part of the screen, as `leaveFrom` has it.
      const part = document.getElementById(window.location.hash.slice(1));
      moveFocus(() => (part ?? shown.current)?.focus());
    }
  }, []);
  return (
    <>
      <div className="staff-head">
        {parent === undefined ? null : (
          <p className="staff-parent">
            <Link to={parent.to} isBack onFollow={parent.onFollow}>
              {parent.title}
            </Link>
          </p>
        )}
        <div>
          <h1 ref={shown} tabIndex={-1}>
            {heading}
          </h1>
          {lead === undefined ? null : <div className="staff-lead">{lead}</div>}
        </div>
        {actions === undefined ? null : (
          <div className="staff-actions">{actions}</div>
        )}
      </div>
      {children}
    </>
  );
}

/**
 * The screen of a resource that is not read: nothing of its own while the
 * read awaits its answer, which the shell says when it takes long, and then
 * why it was refused, under the title `title` of the resource's kind.
 */
export function UnreadPage({
  title,
  parent,
  refusal,
}: {
  readonly title: string;
  readonly parent?: Parent;
  readonly refusal: Refusal | undefined;
}): ReactNode {
  return refusal === undefined ? null : (
    <Page title={title} parent={parent}>
      <RefusalNotice refusal={refusal} />
    </Page>
  );
}
