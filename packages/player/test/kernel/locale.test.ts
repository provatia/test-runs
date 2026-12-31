import {
  findThroughShadowRoots,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import { type Locale } from "@provatia/player-components";
import { ENGLISH } from "@provatia/player-components/locales";
import { INDONESIAN } from "@provatia/player-components/locales";
import { expect, inject, onTestFinished, test } from "vitest";
import { userEvent } from "vitest/browser";

import "../../src/index.ts";
import { openPlayer, textOf } from "./placed-player.ts";
import {
  englishOnly,
  fixedStrings,
  shownTexts,
  textsUntilFirstItem,
} from "./words.ts";

/** `value` with each string in it, or that a function in it gives, marked. */
function marked(value: unknown): unknown {
  if (typeof value === "string") {
    return `«${value}»`;
  }
  if (typeof value === "function") {
    return (...given: unknown[]) =>
      marked((value as (...given: unknown[]) => unknown)(...given));
  }
  if (Array.isArray(value)) {
    return value.map(marked);
  }
  return typeof value === "object" && value !== null && !(value instanceof Node)
    ? Object.fromEntries(
        Object.entries(value).map(([name, entry]) => [name, marked(entry)]),
      )
    : value;
}

/** A locale of a language the packages do not ship, with words of its own. */
const HOST_LOCALE: Locale = {
  language: "ms",
  strings: marked(ENGLISH.strings) as Locale["strings"],
};

/**
 * The language of `element`, as HTML determines it: the `lang` attribute
 * of the element or of its closest ancestor that has one, the ancestors of
 * a shadow root being those of its host.
 */
function languageOf(element: Element): string | null {
  for (
    let node: Node | null = element;
    node !== null;
    node = node instanceof ShadowRoot ? node.host : node.parentNode
  ) {
    if (node instanceof Element && node.hasAttribute("lang")) {
      return node.getAttribute("lang");
    }
  }
  return null;
}

/** The content of a PNP document that asks for the language `language`. */
const asking = (language: string) =>
  `<language-of-interface xml:lang="${language}"/>`;

/**
 * Opens an attempt whose candidate's PNP document holds `needs`, or who has
 * none, in a player given `given`, or no locale, selects a choice, and checks
 * that every interface string the player then shows is that of `locale`, marked
 * with its language, and that none is a string of another locale the packages
 * ship.
 */
async function expectLocaleShown(
  needs: string | undefined,
  locale: Locale,
  given: Locale | undefined = locale,
) {
  const element = await openPlayer(PLANETS, {
    pnpDocument: needs && pnpDocument(needs),
  });
  element.locale = given;
  const { strings } = locale;
  await userEvent.click(
    await whenShown(element, '[data-choice-identifier="ChoiceA"]'),
  );
  await expect
    .poll(() => textOf(element, '[part="status"]'))
    .toBe(strings.save.saved);
  const shown = (selector: string) => findThroughShadowRoots(element, selector);
  const status = shown('[part="status"]');
  const next = shown('[part="next"]');
  const place = shown('[part="place"]');
  const navigation = shown('nav[part="navigation"]');
  const region = shown('section[part="item"]');
  const itemLabel = shown("#item-label");
  expect([
    next?.textContent.trim(),
    place?.querySelector("span")?.textContent.trim(),
    navigation?.getAttribute("aria-label"),
    region?.getAttribute("aria-label"),
    itemLabel?.textContent.trim(),
  ]).toEqual([
    strings.navigation.next,
    strings.progress.shortPlace({ first: 1, last: 1 }, 3),
    strings.navigation.label,
    strings.item.region,
    strings.progress.place({ first: 1, last: 1 }, 3),
  ]);
  for (const text of [status, next, place, navigation, itemLabel]) {
    expect(text && languageOf(text)).toBe(locale.language);
  }
  const own = new Set(fixedStrings(strings));
  const foreign = new Set(
    [ENGLISH, INDONESIAN]
      .filter((shipped) => shipped !== locale)
      .flatMap((shipped) => fixedStrings(shipped.strings))
      .filter((text) => !own.has(text)),
  );
  expect(shownTexts(element).filter((text) => foreign.has(text))).toEqual([]);
}

/** player/design-system#Indonesian interface */
test("a player given the Indonesian locale shows every interface string in Indonesian", async () => {
  await expectLocaleShown(undefined, INDONESIAN);
});

/** player/design-system#Host-supplied locale */
test("a player given a locale of a language the packages do not ship shows that locale's strings", async () => {
  await expectLocaleShown(undefined, HOST_LOCALE);
});

/** player/design-system#Interface language from the PNP document */
test("a player given no locale shows the interface in the language the attempt's PNP document asks for", async () => {
  await expectLocaleShown(asking("id"), INDONESIAN, undefined);
});

/** player/design-system#Host locale over the PNP document */
test("a player given a locale shows the interface in it, whatever language the attempt's PNP document asks for", async () => {
  await expectLocaleShown(asking("id"), ENGLISH);
});

/** player/design-system#Interface language without a locale */
test("a player given no locale shows the interface in English when the packages ship no locale of the language the PNP document asks for", async () => {
  await expectLocaleShown(asking("ja"), ENGLISH, undefined);
});

/** player/design-system#Interface language prohibited */
test("a player given no locale shows the interface in English when the PNP document prohibits the language it names", async () => {
  await expectLocaleShown(
    `${asking("id")}<prohibit-set><language-of-interface/></prohibit-set>`,
    ENGLISH,
    undefined,
  );
});

test("a page that names Indonesian shows the player's first words and first item in Indonesian, and none in English", async () => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  const element = document.createElement("provatia-player");
  element.setAttribute("language", "id");
  element.setAttribute("base-url", inject("kernel"));
  element.setAttribute("token", candidateSessionToken);
  document.body.append(element);
  onTestFinished(() => element.remove());
  const english = englishOnly();
  const texts = await textsUntilFirstItem(element);
  expect(texts.filter((text) => english.has(text))).toEqual([]);
  expect(textOf(element, '[part="next"]')).toBe(
    INDONESIAN.strings.navigation.next,
  );
});
