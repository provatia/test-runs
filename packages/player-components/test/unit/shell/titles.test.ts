/** The titles of an author on a narrow screen, wherever the shell shows one. */
import { layoutFindings } from "@provatia/browser-testing/layout";
import type { ItemView } from "@provatia/kernel-client";
import { expect, onTestFinished, test } from "vitest";

import { movesWith, snapshotAt } from "../../../samples/attempts.ts";
import type { ItemKey } from "../../../src/index.ts";
import "../../../src/shell/later-components.ts";
import "../../../src/shell/part-schedule.ts";
import { placeInPage } from "../../placed-item.ts";
import { resizeViewport } from "../../viewport.ts";

/** A title with a word wider than the screen at twice the text size. */
const TITLE = "Mempertanggungjawabkan pilihan";

/** The moves of a test whose third item is a page with that title. */
const MOVES = movesWith({ titles: { I3: TITLE } });

/** The third item. */
const TITLED = ["I3"] as ItemKey[];

/** Places what `create` makes, with `properties`, once it shows them. */
async function placed<Name extends keyof HTMLElementTagNameMap>(
  name: Name,
  properties: Partial<HTMLElementTagNameMap[Name]>,
): Promise<void> {
  const element = Object.assign(document.createElement(name), properties);
  placeInPage(element);
  await expect.poll(() => element.shadowRoot?.textContent).toContain(TITLE);
}

/** player/design-system#Word wider than the screen */
test.for([
  [
    "a notice",
    async () =>
      placed("provatia-notices", {
        snapshot: snapshotAt("I1", {
          item: { item: "I1", number: 1, moves: MOVES } as ItemView,
          unsentItems: TITLED,
        }),
      }),
  ],
  [
    "the page before the end",
    async () =>
      placed("provatia-answer-check", {
        moves: MOVES,
        flagged: TITLED,
        position: "I4" as ItemKey,
      }),
  ],
  [
    "the page that awaits a test part",
    async () =>
      placed("provatia-part-schedule", {
        snapshot: {
          positionChange: "moved",
          status: {
            awaiting_test_part: {
              identifier: "part",
              number: 2,
              title: TITLE,
              opens_at: "2026-12-19T02:25:00Z",
            },
          },
          untilOpening: 900,
        },
      }),
  ],
] as const)(
  "with its text at twice its size on a screen 320 pixels wide, %s breaks a title that is wider",
  async ([, place]) => {
    await resizeViewport(320, 640);
    document.documentElement.style.fontSize = "200%";
    onTestFinished(() => document.documentElement.removeAttribute("style"));
    await place();
    expect(layoutFindings()).toEqual([]);
  },
);
