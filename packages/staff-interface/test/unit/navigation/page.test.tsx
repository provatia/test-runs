import "@provatia/tokens/tokens.css";
import { expect, test } from "vitest";
import { page } from "vitest/browser";

import { Button } from "../../../src/components/button.tsx";
import "../../../src/components/components.css";
import { Page } from "../../../src/navigation/page.tsx";
import "../../../src/staff.css";
import { showScreen } from "../../support.tsx";

/** platform/staff-interface/accessibility#Long name on a phone */
test("at 320 CSS pixels a long name keeps its words whole, and what is done goes under it", async () => {
  await page.viewport(320, 640);
  const { host } = showScreen(
    <Page
      title="Citra Kusumawardhani Suryaningrat Hadiwinoto"
      actions={<Button>Lainnya</Button>}
    >
      {null}
    </Page>,
  );
  const heading = host.querySelector("h1");
  const text = heading?.firstChild;
  if (!heading || !text) {
    throw new Error("the page has no title");
  }
  const words = [...(text.textContent ?? "").matchAll(/\S+/g)].map((word) => {
    const range = document.createRange();
    range.setStart(text, word.index);
    range.setEnd(text, word.index + word[0].length);
    return range.getClientRects().length;
  });
  expect(words).toEqual([1, 1, 1, 1]);
  const button = host.querySelector("button");
  expect(button?.getBoundingClientRect().top).toBeGreaterThanOrEqual(
    heading.getBoundingClientRect().bottom,
  );
  expect(document.documentElement.scrollWidth).toBe(320);
});
