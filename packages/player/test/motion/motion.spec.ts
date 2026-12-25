import { expect, test } from "@playwright/test";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import { openHostPage } from "@provatia/player-testing/host-page";

/**
 * The elements of the page, those of every shadow root included, whose
 * computed styles animate a change: a transition or an animation of a
 * duration other than zero.
 */
function animatedElements(): string[] {
  const animated: string[] = [];
  const visit = (scope: ParentNode) => {
    for (const element of scope.querySelectorAll("*")) {
      const style = getComputedStyle(element);
      const durations = [
        ...style.transitionDuration.split(","),
        ...style.animationDuration.split(","),
      ].map((duration) => Number.parseFloat(duration));
      if (durations.some((duration) => duration > 0)) {
        animated.push(element.localName);
      }
      if (element.shadowRoot !== null) {
        visit(element.shadowRoot);
      }
    }
  };
  visit(document);
  return animated;
}

/** player/design-system#Reduced motion */
test("when the system requests reduced motion, the player shows the next item with no animated transition", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  await openHostPage(page, candidateSessionToken);
  await page.locator('[part="next"]').click();
  await expect(page.getByText("Which planet is the largest?")).toBeVisible();
  expect(await page.evaluate(animatedElements)).toEqual([]);
  expect(await page.evaluate(() => document.getAnimations().length)).toBe(0);
});

test("without the request for reduced motion, the controls animate their changes", async ({
  page,
}) => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  await openHostPage(page, candidateSessionToken);
  await expect(page.locator('[part="next"]')).toBeVisible();
  expect(await page.evaluate(animatedElements)).toContain("button");
});
