/** The size of the viewport a test's page is laid out in. */
import { onTestFinished } from "vitest";
import { page } from "vitest/browser";

/**
 * The viewport Vitest gives a test page, in CSS pixels: the default of its
 * option `browser.viewport`.
 */
export const DEFAULT_VIEWPORT = { width: 414, height: 896 };

/**
 * Sets the viewport to `width` by `height` CSS pixels until the test
 * finishes, when the next test finds the default again.
 */
export async function resizeViewport(
  width: number,
  height: number,
): Promise<void> {
  await page.viewport(width, height);
  onTestFinished(async () => {
    await page.viewport(DEFAULT_VIEWPORT.width, DEFAULT_VIEWPORT.height);
  });
}
