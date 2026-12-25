import { expect, test } from "vitest";

import "@provatia/tokens/tokens.css";
import "@provatia/tokens/parts/page.css";
import "../../../src/components/components.css";
import { showScreen } from "../../support.tsx";

/** The levels of heading a screen uses. */
const LEVELS = ["h1", "h2", "h3", "h4", "h5"] as const;

test("each level of heading is smaller than the one above it, and the last heavier than the label of a field", () => {
  const { host } = showScreen(
    <>
      {LEVELS.map((Level) => (
        <Level key={Level}>{Level}</Level>
      ))}
      <label className="provatia-field-label">Title</label>
    </>,
  );
  const type = [...host.children].map((element) => {
    const style = getComputedStyle(element);
    return [Number.parseFloat(style.fontSize), Number(style.fontWeight)];
  });
  expect(type).toEqual([
    [28, 640],
    [24, 640],
    [20, 640],
    [18, 640],
    [16, 640],
    [16, 560],
  ]);
});
