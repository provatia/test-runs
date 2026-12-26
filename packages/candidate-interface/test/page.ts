/** What every browser test of the candidate pages reads of a page. */
import { expect, type Page } from "@playwright/test";

/** The path the assessment platform serves the candidate pages under. */
export const PAGES = "/candidate/";

/** Expects `page` to show the page titled `title`. */
export async function expectPage(page: Page, title: string): Promise<void> {
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(title);
}

/**
 * Has the document it runs in say that its tab is hidden, or shown again:
 * Playwright shows every tab.
 */
export function tellHidden(isHidden: boolean): void {
  Object.defineProperty(document, "visibilityState", {
    configurable: true,
    get: () => (isHidden ? "hidden" : "visible"),
  });
  document.dispatchEvent(new Event("visibilitychange"));
}
