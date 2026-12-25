/**
 * The time the host page first shows the first item's prompt, taken in the
 * page at the frame that shows it, so that neither a test's polling nor its
 * round trips to a throttled page add to it.
 */
import type { Page } from "@playwright/test";

/**
 * Records in `window.promptVisibleAt` when the frame that first shows the
 * prompt began: an init script of the page.
 */
export function watchPrompt(): void {
  const find = (root: ParentNode): Element | undefined => {
    const found = root.querySelector('[part="prompt"]');
    if (found !== null) {
      return found;
    }
    for (const element of root.querySelectorAll("*")) {
      const inside =
        element.shadowRoot === null ? undefined : find(element.shadowRoot);
      if (inside !== undefined) {
        return inside;
      }
    }
    return undefined;
  };
  const watch = (time: DOMHighResTimeStamp) => {
    if (find(document)?.checkVisibility() === true) {
      window.promptVisibleAt = time;
    } else {
      requestAnimationFrame(watch);
    }
  };
  requestAnimationFrame(watch);
}

/**
 * When the frame that first showed the prompt on `page` began, in ms since
 * the page opened: a test may see the prompt before that frame has run.
 */
export async function promptVisibleAt(page: Page): Promise<number> {
  const time = await page.waitForFunction(() => window.promptVisibleAt ?? 0);
  return time.jsonValue();
}

declare global {
  interface Window {
    /** What `watchPrompt` records, once the frame has run. */
    promptVisibleAt?: number;
  }
}
