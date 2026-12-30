import "@provatia/tokens/tokens.css";
import { expect, test } from "vitest";
import { page } from "vitest/browser";

import { Button } from "../../../src/components/button.tsx";
import "../../../src/components/components.css";
import { Page } from "../../../src/navigation/page.tsx";
import "../../../src/staff.css";
import { brokenWords, showScreen } from "../../support.tsx";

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
  expect(brokenWords(heading)).toEqual([]);
  const button = host.querySelector("button");
  expect(button?.getBoundingClientRect().top).toBeGreaterThanOrEqual(
    heading?.getBoundingClientRect().bottom ?? NaN,
  );
  expect(document.documentElement.scrollWidth).toBe(320);
});
