/** What the player shows in words, as the tests of its language read it. */
import {
  allThroughShadowRoots,
  findThroughShadowRoots,
} from "@provatia/browser-testing/shadow-roots";
import { ENGLISH, INDONESIAN } from "@provatia/player-components/locales";

/** The strings of `strings` that take no parameter, at any depth. */
export function fixedStrings(strings: object): string[] {
  return Object.values(strings).flatMap((value: unknown) => {
    if (typeof value === "string") {
      return [value];
    }
    return typeof value === "object" && value !== null
      ? fixedStrings(value)
      : [];
  });
}

/**
 * Each text `element` and the shadow roots under it show, and each name,
 * description, or hint an attribute gives one of their elements.
 */
export function shownTexts(element: Element): string[] {
  const scope = element.shadowRoot ?? element;
  return [element, ...allThroughShadowRoots(scope, "*")].flatMap((shown) => [
    ...[...shown.childNodes]
      .filter((node) => node.nodeType === Node.TEXT_NODE)
      .map((node) => node.textContent?.trim() ?? ""),
    ...["aria-label", "aria-valuetext", "placeholder", "title"].map(
      (name) => shown.getAttribute(name) ?? "",
    ),
  ]);
}

/**
 * Each text the player `element` shows, at every frame until its first item
 * is shown, and once it is.
 */
export async function textsUntilFirstItem(element: Element): Promise<string[]> {
  const texts: string[] = [];
  const isShown = () =>
    findThroughShadowRoots(element, '[data-choice-identifier="ChoiceA"]') !==
    undefined;
  await new Promise<void>((resolve) => {
    const look = () => {
      texts.push(...shownTexts(element));
      if (isShown()) {
        resolve();
      } else {
        requestAnimationFrame(look);
      }
    };
    look();
  });
  return texts;
}

/** The strings of English that Indonesian words differently. */
export function englishOnly(): Set<string> {
  const indonesian = new Set(fixedStrings(INDONESIAN.strings));
  return new Set(
    fixedStrings(ENGLISH.strings).filter((text) => !indonesian.has(text)),
  );
}
