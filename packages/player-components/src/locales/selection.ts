import { selectLanguage } from "./language-selection.js";
import type { Locale, Strings } from "./locale.js";

/**
 * The languages the package ships a locale in, each with the loading of its
 * locale, which comes with a part of its own when it is first asked for: a
 * candidate reads one language, and the code that loads first holds none.
 */
const SHIPPED = {
  en: async () => (await import("./english.js")).ENGLISH,
  id: async () => (await import("./indonesian.js")).INDONESIAN,
} as const satisfies Readonly<Record<string, () => Promise<Locale>>>;

/**
 * The language of the locale an interface shows for `languages`, the
 * host's and then the PNP document's interface languages in their order:
 * the first the package ships a locale in, and otherwise English.
 *
 * @example
 * ```ts
 * import { shippedLanguage } from "@provatia/player-components";
 *
 * // A PNP document that asks for Javanese, then Indonesian.
 * console.log(shippedLanguage(["jv", "id"])); // "id"
 * ```
 */
export function shippedLanguage(
  languages: readonly string[],
): keyof typeof SHIPPED {
  return (
    selectLanguage(
      languages,
      Object.keys(SHIPPED) as (keyof typeof SHIPPED)[],
    ) ?? "en"
  );
}

/**
 * The locale the package ships in the language {@link shippedLanguage}
 * chooses for `languages`, once its part has loaded.
 *
 * @example
 * ```ts
 * import { loadLocale } from "@provatia/player-components";
 *
 * const locale = await loadLocale(["id"]);
 * console.log(locale.strings.navigation.next); // "Lanjut"
 * ```
 */
export function loadLocale(languages: readonly string[]): Promise<Locale> {
  return SHIPPED[shippedLanguage(languages)]();
}

/** The loading of words in each language the package ships. */
export type ShippedWords<Words> = Readonly<
  Record<keyof typeof SHIPPED, () => Promise<Words>>
>;

/**
 * The words of `group`, which load once a component needs them: those the
 * locale gives, or else those of `shipped` in its language.
 */
export async function shippedWords<Group extends keyof Strings>(
  { language, strings }: Locale,
  group: Group,
  shipped: ShippedWords<NonNullable<Strings[Group]>>,
): Promise<NonNullable<Strings[Group]>> {
  return strings[group] ?? (await shipped[shippedLanguage([language])]());
}
