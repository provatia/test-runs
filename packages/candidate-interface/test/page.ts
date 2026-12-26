/** What every browser test of the candidate pages reads of a page. */
import { expect, type Page } from "@playwright/test";

/** The path the assessment platform serves the candidate pages under. */
export const PAGES = "/candidate/";

/** Expects `page` to show the page titled `title`. */
export async function expectPage(page: Page, title: string): Promise<void> {
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(title);
}
