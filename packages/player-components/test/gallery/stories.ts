/**
 * The stories and documentation pages of the built gallery, and showing a
 * story in a page.
 */
import { expect, type Page } from "@playwright/test";
import { builtGallery } from "@provatia/browser-testing/gallery";
import { MAX_WAIT_MILLISECONDS } from "@provatia/kernel-testing/waits";
import type { Variant } from "@provatia/tokens";

/**
 * The entries of the built gallery, built from the package's components,
 * samples, entries, and Storybook configuration, the complete player and
 * its entry, the attempt controller and the kernel's client they import,
 * the modules of the portable custom interaction the gallery serves, the
 * parts, and the token files and the build script of the tokens'
 * stylesheet; not the stylesheet itself, which every build writes again,
 * changed or not.
 */
export const GALLERY = builtGallery(
  new URL("../../storybook-static/index.json", import.meta.url),
  [
    "../../src/",
    "../../samples/",
    "../../gallery/",
    "../../.storybook/",
    "../../../player/src/",
    "../../../player/gallery/",
    "../../../attempt-controller/src/",
    "../../../kernel-client/src/",
    "../../../../content/moons/modules/",
    "../../../tokens/src/parts/",
    "../../../tokens/tokens/",
    "../../../tokens/scripts/",
  ].map((path) => new URL(path, import.meta.url)),
  "pnpm --filter @provatia/player-components build-gallery",
);

/** The stories of the built gallery. */
export const STORIES = GALLERY.stories;

/** The stories of `interaction`, of which the gallery has one at least. */
export function storiesOf(interaction: string): typeof STORIES {
  const found = STORIES.filter(({ id }) =>
    id.startsWith(`interactions-${interaction}--`),
  );
  if (found.length === 0) {
    throw new Error(`the gallery has no story of the ${interaction}`);
  }
  return found;
}

/**
 * Shows the story `id` in `variant`, on a phone where it is one of a narrow
 * screen, and resolves once every component of the story has rendered; an
 * error of the page fails the test.
 */
export async function showStory(
  page: Page,
  id: string,
  variant: Variant,
): Promise<void> {
  const errors: Error[] = [];
  page.on("pageerror", (error) => errors.push(error));
  if (id.endsWith("-narrow")) {
    await page.setViewportSize({ width: 320, height: 640 });
  }
  await page.goto(
    `/iframe.html?id=${id}&viewMode=story&globals=variant:${variant}`,
  );
  // Storybook renders the story after the page loads; its root then holds
  // the components as children, and every component of the story has
  // rendered once its update is complete.
  await page.locator("#storybook-root > *").first().waitFor();
  await page.locator("#storybook-root").evaluate(async (root) => {
    await Promise.all(
      [...root.querySelectorAll("*")]
        .filter((element) => element.localName.startsWith("provatia-"))
        .map(async (element) => {
          await customElements.whenDefined(element.localName);
          // That of an item which does not load rejects, and what the item then
          // shows is a state of its own.
          await (
            element as HTMLElement & { updateComplete: Promise<boolean> }
          ).updateComplete.catch(() => undefined);
        }),
    );
  });
  // A complete player given a token opens its attempt from the kernel's
  // stand-in after its first update, and has opened it once it shows its
  // item, its review, or the words of the break the candidate is on.
  await page.waitForFunction(
    () =>
      [...document.querySelectorAll("provatia-player")].every(
        (player) =>
          !(player as HTMLElement & { token?: string }).token ||
          player.shadowRoot?.querySelector("provatia-review") != null ||
          player.shadowRoot
            ?.querySelector("provatia-break")
            ?.shadowRoot?.querySelector("h2") != null ||
          (
            player.shadowRoot?.querySelector("provatia-item") as
              (HTMLElement & { markup?: string }) | null | undefined
          )?.markup !== undefined,
      ),
    undefined,
    { timeout: MAX_WAIT_MILLISECONDS },
  );
  // A recording interaction has the browser's answer about the microphone
  // once it no longer says what the microphone is for.
  await page.waitForFunction(
    () => {
      const asking = (root: ParentNode): boolean =>
        [...root.querySelectorAll("*")].some(
          (element) =>
            element.matches('[data-phase="asking"]') ||
            (element.shadowRoot !== null && asking(element.shadowRoot)),
        );
      return !asking(document);
    },
    undefined,
    { timeout: MAX_WAIT_MILLISECONDS },
  );
  // What the candidate did has failed, or the kernel has ended the attempt.
  await page.locator('[aria-busy="true"]').waitFor({ state: "detached" });
  // A story that acts once its components have updated, as by pressing a
  // control, starts a further update; the story is shown once no component,
  // through the shadow roots, has one pending.
  await page.waitForFunction(
    () => {
      const pending = (root: ParentNode): boolean =>
        [...root.querySelectorAll("*")].some(
          (element) =>
            (element.localName.startsWith("provatia-") &&
              (element as HTMLElement & { isUpdatePending?: boolean })
                .isUpdatePending === true) ||
            (element.shadowRoot !== null && pending(element.shadowRoot)),
        );
      return !pending(document);
    },
    undefined,
    { timeout: MAX_WAIT_MILLISECONDS },
  );
  expect(errors).toEqual([]);
}
