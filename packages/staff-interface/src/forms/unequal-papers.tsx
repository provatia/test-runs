/**
 * That the papers of a test are not worth the same, where a section gives
 * each candidate some of its questions, of different points: from how many to
 * how many points, by which sections, and that a score out of 100 evens it
 * out.
 */
import type { PaperPoints } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { Notice } from "../components/index.ts";
import { useStrings } from "../locales/localization.tsx";

/** The notice of papers worth `points`, with the way out as `children`. */
export function UnequalPapers({
  points,
  children,
}: {
  readonly points: PaperPoints;
  readonly children: ReactNode;
}): ReactNode {
  const { unequalPapers: words } = useStrings();
  const { least, most, sections } = points;
  return (
    <Notice>
      <p>
        <strong>{words.worth(least, most)}</strong>
      </p>
      <p>
        {sections
          .map(({ title, select, items }) => words.drawn(title, select, items))
          .join(" ")}{" "}
        {words.evened}
      </p>
      {children}
    </Notice>
  );
}
