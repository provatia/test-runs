import { whenShown } from "@provatia/browser-testing/shadow-roots";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import { expect, onTestFinished, test } from "vitest";
import { userEvent } from "vitest/browser";

import "../../src/index.ts";
import { openPlayer, placePlayer } from "./placed-player.ts";

/** The attributes whose text a browser shows or speaks for an element. */
const SHOWN_ATTRIBUTES = ["alt", "title", "aria-label", "placeholder", "src"];

/**
 * The background colour of `element`, with the pointer moved off it so that
 * no hover colour stands in for its own, once its transitions have ended, since
 * a control eases into the colour of its state when it is shown. A
 * transition that a later one replaces is cancelled, which rejects its
 * `finished` promise, so the wait repeats until none is running.
 */
async function settledBackground(element: Element): Promise<string> {
  await userEvent.unhover(element);
  for (
    let running = element.getAnimations();
    running.length > 0;
    running = element.getAnimations()
  ) {
    await Promise.allSettled(running.map((animation) => animation.finished));
  }
  return getComputedStyle(element).backgroundColor;
}

/**
 * The texts in `root` and the shadow roots under it that name Provatia:
 * text outside a stylesheet or script, and the attributes of
 * {@link SHOWN_ATTRIBUTES}, an image's address among them.
 */
function namesOfProvatia(root: Element | ShadowRoot): string[] {
  const names: string[] = [];
  const walker = document.createTreeWalker(
    root,
    NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT,
  );
  for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
    if (node instanceof Element) {
      const element = node;
      names.push(
        ...SHOWN_ATTRIBUTES.map((name) => element.getAttribute(name) ?? ""),
      );
      if (element.shadowRoot !== null) {
        names.push(...namesOfProvatia(element.shadowRoot));
      }
    } else if (node.parentElement?.closest("style, script") == null) {
      names.push(node.textContent ?? "");
    }
  }
  return names.filter((text) => /provatia/i.test(text));
}

/** player/design-system#Host theme */
test("the player renders with the theme the host page supplies", async () => {
  const theme = document.createElement("style");
  theme.textContent = `:root {
    --provatia-semantic-color-surface-default: rgb(250, 244, 236);
    --provatia-semantic-color-action-default: rgb(122, 28, 64);
    --provatia-semantic-font-family-body: Georgia, serif;
  }`;
  document.head.append(theme);
  onTestFinished(() => theme.remove());
  const element = await openPlayer(PLANETS);
  const next = await whenShown(element, '[part="next"]');
  expect(getComputedStyle(element)).toMatchObject({
    backgroundColor: "rgb(250, 244, 236)",
    fontFamily: "Georgia, serif",
  });
  expect(await settledBackground(next)).toBe("rgb(122, 28, 64)");
});

/** player/design-system#Host theme */
test("the player inside an element that names a variant renders with the host theme's values for that variant", async () => {
  // The rules follow those of the default theme's stylesheet in their
  // order, as the player guide's Themes section shows.
  const theme = document.createElement("style");
  theme.textContent = `:root {
    --provatia-semantic-color-surface-default: rgb(250, 244, 236);
    --provatia-semantic-color-action-default: rgb(122, 28, 64);
    --provatia-semantic-font-family-body: Georgia, serif;
  }
  [data-provatia-variant="dark"] {
    --provatia-semantic-color-surface-default: rgb(28, 22, 18);
    --provatia-semantic-color-action-default: rgb(240, 168, 196);
  }`;
  document.head.append(theme);
  const variant = document.createElement("div");
  variant.dataset["provatiaVariant"] = "dark";
  document.body.append(variant);
  onTestFinished(() => {
    variant.remove();
    theme.remove();
  });
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  const element = placePlayer(candidateSessionToken, variant);
  const next = await whenShown(element, '[part="next"]');
  expect(getComputedStyle(element)).toMatchObject({
    backgroundColor: "rgb(28, 22, 18)",
    fontFamily: "Georgia, serif",
  });
  expect(await settledBackground(next)).toBe("rgb(240, 168, 196)");
});

/** player/design-system#Default theme without a mark */
test("the complete player in the default theme shows nothing that names Provatia", async () => {
  const element = await openPlayer(PLANETS);
  await whenShown(element, "[data-choice-identifier]");
  await whenShown(element, '[part="next"]');
  expect(namesOfProvatia(document.body)).toEqual([]);
});
