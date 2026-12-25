/** The drawings of the further kinds of question. */
import type { ReactNode } from "react";

import type { FurtherKind } from "./asked.ts";

/** A box, and a line of text, each at its place and with its width. */
const box = (x: number, y: number, width: number, height: number) =>
  `M${String(x)} ${String(y)}h${String(width)}v${String(height)}h-${String(width)}z`;

/** What is drawn thin, and what is drawn as text, of each kind. */
const DRAWN: Readonly<
  Record<FurtherKind, { readonly thin: string; readonly text: string }>
> = {
  pairs: {
    thin: `${box(1, 4, 32, 20)}${box(1, 32, 32, 20)}${box(57, 4, 32, 20)}${box(57, 32, 32, 20)}M33 14 57 42M33 42 57 14`,
    text: "",
  },
  gaps: {
    thin: box(28, 18, 33, 18),
    text: "M5 7h80M5 27h16M69 27h16M5 47h48",
  },
  words: {
    thin: box(24, 17, 37, 20),
    text: "M5 7h80M5 27h12M34 27h17M68 27h17M5 47h48",
  },
  places: {
    thin: `${box(1, 4, 88, 48)}${box(12, 12, 20, 16)}M75 34a10 10 0 1 1-20 0 10 10 0 1 1 20 0`,
    text: "M65 34h0",
  },
  labels: {
    thin: `${box(1, 2, 88, 34)}${box(10, 10, 24, 14)}${box(54, 14, 24, 14)}${box(10, 42, 24, 13)}${box(54, 42, 24, 13)}`,
    text: "M18 48.5h8M62 48.5h8",
  },
  parts: {
    thin: `${box(1, 2, 88, 23)}${box(1, 31, 88, 23)}`,
    text: "M12 13h40M12 42h54",
  },
};

/** The drawing of `kind`, which its name beside it says. */
export function Drawing({ kind }: { readonly kind: FurtherKind }): ReactNode {
  const { thin, text } = DRAWN[kind];
  return (
    <svg
      viewBox="0 0 90 56"
      className="staff-question-drawing"
      aria-hidden="true"
      focusable="false"
    >
      <path d={thin} />
      <path d={text} className="staff-question-drawing-text" />
    </svg>
  );
}
