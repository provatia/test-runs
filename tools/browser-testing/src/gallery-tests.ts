/**
 * The tests of a gallery a package declares in its Playwright suite: a
 * screenshot of each story in each variant, the axe-core rules of WCAG 2.2
 * level AA on each, and each entry's page of its documentation and every
 * story.
 */
import { AxeBuilder } from "@axe-core/playwright";
import { expect, type Page, test } from "@playwright/test";
import { type Variant, VARIANTS } from "@provatia/tokens";

import type { BuiltGallery } from "./gallery.ts";
import {
  type AcceptedIncomplete,
  WCAG_TAGS,
  type WcagFinding,
  wcagFindings,
} from "./wcag.ts";

/** Shows the story `id` in `variant` on `page`, once it has rendered. */
export type ShowStory = (
  page: Page,
  id: string,
  variant: Variant,
) => Promise<void>;

/**
 * Each story of `gallery` in the variants `variantsOf` gives it, all unless
 * given, captured in the root of the story, or in the whole viewport while a
 * modal dialog is open, which covers it from outside the root, and compared
 * with its committed screenshot.
 */
export function testScreenshots(
  gallery: BuiltGallery,
  show: ShowStory,
  variantsOf: (id: string) => readonly Variant[] = () => VARIANTS,
): void {
  for (const { id } of gallery.stories) {
    for (const variant of variantsOf(id)) {
      test(`${id} in the ${variant} variant`, async ({ page }) => {
        await show(page, id, variant);
        const name = `${id}--${variant}.png`;
        const dialog = page
          .getByRole("alertdialog")
          .or(page.locator("dialog:modal"));
        if ((await dialog.count()) > 0) {
          await expect(page).toHaveScreenshot(name);
        } else {
          await expect(page.locator("#storybook-root")).toHaveScreenshot(name);
        }
      });
    }
  }
}

/**
 * The parts of the elements `page` shows, through every shadow root, as
 * `part` names them.
 */
async function shownParts(page: Page): Promise<Set<string>> {
  return new Set(
    await page.evaluate(() => {
      const parts: string[] = [];
      const visit = (root: Document | ShadowRoot) => {
        for (const element of root.querySelectorAll("*")) {
          parts.push(...element.part);
          if (element.shadowRoot !== null) {
            visit(element.shadowRoot);
          }
        }
      };
      visit(document);
      return parts;
    }),
  );
}

/**
 * What of the axe-core rules of WCAG 2.2 level AA fails a test of `page`,
 * but for the undecided results of `accepted`.
 */
export async function wcagFailures(
  page: Page,
  accepted: readonly AcceptedIncomplete[],
): Promise<WcagFinding[]> {
  return wcagFindings(
    await new AxeBuilder({ page }).withTags(WCAG_TAGS).analyze(),
    accepted,
    await shownParts(page),
  );
}

/** Each story of `gallery`, in each variant, has no {@link wcagFailures}. */
export function testAccessibility(
  gallery: BuiltGallery,
  show: ShowStory,
  accepted: readonly AcceptedIncomplete[],
): void {
  for (const { id } of gallery.stories) {
    for (const variant of VARIANTS) {
      test(`${id} in the ${variant} variant meets WCAG 2.2 level AA`, async ({
        page,
      }) => {
        await show(page, id, variant);
        expect(await wcagFailures(page, accepted)).toEqual([]);
      });
    }
  }
}

/**
 * In the page: notes, as `__provatiaDocsRendered`, when Storybook says on its
 * channel that the page of documentation has rendered, its event
 * `docsRendered`, of each channel the preview sets as it starts.
 */
function noteDocsRendered(): void {
  const page = globalThis as typeof globalThis & {
    __provatiaDocsRendered?: true;
  };
  let channel: unknown;
  Object.defineProperty(globalThis, "__STORYBOOK_ADDONS_CHANNEL__", {
    configurable: true,
    get: () => channel,
    set: (value: { on: (event: string, listener: () => void) => void }) => {
      channel = value;
      value.on("docsRendered", () => {
        page.__provatiaDocsRendered = true;
      });
    },
  });
}

/** Each entry of `gallery` opens on a page of its documentation and every story. */
export function testDocumentationPages(gallery: BuiltGallery): void {
  for (const title of new Set(gallery.stories.map((story) => story.title))) {
    test(`the entry ${title} opens on a page of its documentation and every story`, async ({
      page,
    }) => {
      const documentation = gallery.documentationPages.find(
        (entry) => entry.title === title,
      );
      expect(documentation, `the documentation page of ${title}`).toBeDefined();
      await page.addInitScript(noteDocsRendered);
      await page.goto(
        `/iframe.html?id=${documentation?.id ?? ""}&viewMode=docs`,
      );
      // A page of many stories takes long to render on a loaded machine.
      await page.waitForFunction(
        () =>
          (globalThis as { __provatiaDocsRendered?: true })
            .__provatiaDocsRendered === true,
      );
      for (const story of gallery.stories.filter(
        (each) => each.title === title,
      )) {
        await expect(
          page.locator(`#anchor--${story.id}`),
          `the story ${story.name}`,
        ).toBeVisible();
      }
    });
  }
}
