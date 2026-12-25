import { expect, test } from "@playwright/test";

import { showStory, STORIES } from "./stories.ts";

for (const { id } of STORIES.filter(({ id }) => id.endsWith("--disabled"))) {
  test(`${id} draws each button that cannot be pressed as unavailable`, async ({
    page,
  }) => {
    await page.emulateMedia({ reducedMotion: "reduce" });
    await showStory(page, id, "light");
    const buttons = page.locator(
      '.provatia-button:is(:disabled, [aria-disabled="true"])',
    );
    const areUnavailable = await buttons.evaluateAll((elements) =>
      elements.map((element) => {
        const swatch = document.createElement("div");
        swatch.style.background =
          "var(--provatia-semantic-color-surface-disabled)";
        element.after(swatch);
        const unavailable = getComputedStyle(swatch).backgroundColor;
        swatch.remove();
        return getComputedStyle(element).backgroundColor === unavailable;
      }),
    );
    expect(areUnavailable).not.toContain(false);
  });
}
