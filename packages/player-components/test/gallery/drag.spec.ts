import { expect, test } from "@playwright/test";

import { dragFindings, recordPointerCaptures } from "./drag-findings.ts";
import { showStory, STORIES } from "./stories.ts";

/**
 * In the page: takes the equivalent without dragging from each element
 * that `selector` finds in the gap match interaction the story's item
 * shows, and, where `freesTouch`, lets a touch on it scroll.
 */
function withoutEquivalents({
  selector,
  freesTouch,
}: {
  readonly selector: string;
  readonly freesTouch: boolean;
}): void {
  const component = document
    .querySelector("provatia-item")
    ?.shadowRoot?.querySelector('[part="body"]')
    ?.shadowRoot?.querySelector("provatia-gap-match-interaction");
  for (const part of component?.shadowRoot?.querySelectorAll<HTMLElement>(
    selector,
  ) ?? []) {
    part.removeAttribute("data-drag-equivalent");
    if (freesTouch) {
      part.style.touchAction = "auto";
    }
  }
}

test.beforeEach(async ({ page }) => {
  await page.addInitScript(recordPointerCaptures);
});

/**
 * Every element of every story that starts a drag names the controls that
 * do the same without dragging, and the keyboard reaches each, as
 * "Equivalent without dragging" of `specs/player/design-system` requires;
 * the rendering fixtures run by tapping prove each equivalent works.
 */
for (const { id } of STORIES) {
  test(`${id} has an equivalent without dragging for every drag`, async ({
    page,
  }) => {
    await showStory(page, id, "light");
    expect(await page.evaluate(dragFindings)).toEqual([]);
  });
}

test("a gap match interaction whose choices name no equivalent fails the check", async ({
  page,
}) => {
  await showStory(page, "interactions-gap-match-interaction--default", "light");
  await page.evaluate(withoutEquivalents, {
    selector: "[data-drag-equivalent]",
    freesTouch: false,
  });
  const findings = await page.evaluate(dragFindings);
  expect(findings.length).toBeGreaterThan(0);
  expect(
    findings.every((finding) =>
      finding.endsWith("drags without an equivalent"),
    ),
  ).toBe(true);
});

test("a gap match interaction whose choices start a drag with neither a touch action nor an equivalent fails the check", async ({
  page,
}) => {
  await showStory(page, "interactions-gap-match-interaction--default", "light");
  await page.evaluate(withoutEquivalents, {
    selector: ".handle",
    freesTouch: true,
  });
  const findings = await page.evaluate(dragFindings);
  expect(findings.length).toBeGreaterThan(0);
  expect(
    findings.every((finding) =>
      finding.endsWith("starts a drag that a touch scrolls instead"),
    ),
  ).toBe(true);
});
