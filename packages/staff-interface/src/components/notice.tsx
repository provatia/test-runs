/**
 * A notice of the staff interface: what an operation did, announced
 * politely, or why it was refused, announced at once.
 */
import type { ReactNode } from "react";

/** Whether a notice reports what was done or why it was refused. */
export type NoticeTone = "info" | "error";

/** The properties of a notice. */
export interface NoticeProps {
  /** What the notice says. */
  readonly children: ReactNode;
  /** `error` for a refusal; `info` otherwise. */
  readonly tone?: NoticeTone;
}

/** A notice. */
export function Notice({ children, tone = "info" }: NoticeProps): ReactNode {
  return (
    <div
      className="provatia-notice"
      data-tone={tone}
      role={tone === "error" ? "alert" : "status"}
    >
      {children}
    </div>
  );
}
