/**
 * The stories and documentation pages of the built gallery, and showing a
 * story in a page.
 */
import type { Page } from "@playwright/test";
import { builtGallery } from "@provatia/browser-testing/gallery";
import type { Variant } from "@provatia/tokens";

/**
 * The entries of the built gallery, built from the components, the
 * text editor, the entries, and the Storybook configuration, the parts, and the token files and
 * the build script of the tokens' stylesheet; not the stylesheet itself, which
 * every build writes again, changed or not.
 */
export const GALLERY = builtGallery(
  new URL("../../storybook-static/index.json", import.meta.url),
  [
    "../../src/components/",
    "../../src/locales/text-editor/",
    "../../src/screens/item-bank/question/text/",
    "../../gallery/",
    "../../.storybook/",
    "../../../tokens/src/parts/",
    "../../../tokens/tokens/",
    "../../../tokens/scripts/",
  ].map((path) => new URL(path, import.meta.url)),
  "pnpm --filter @provatia/staff-interface build-gallery",
);

/**
 * Shows the story `id` in `variant`, and resolves once React has rendered
 * it, a story of the focused state has focused its control, and the fonts
 * it uses have loaded.
 */
export async function showStory(
  page: Page,
  id: string,
  variant: Variant,
): Promise<void> {
  await page.goto(
    `/iframe.html?id=${id}&viewMode=story&globals=variant:${variant}`,
  );
  // Storybook renders the story after the page loads; its root then holds
  // what the story renders.
  await page.locator("#storybook-root > *").first().waitFor();
  await page.locator("[data-focus-pending]").waitFor({ state: "detached" });
  // A player of a recording has read its length.
  await page.locator('[aria-busy="true"]').waitFor({ state: "detached" });
  await page.evaluate(async () => {
    await document.fonts.ready;
  });
}
