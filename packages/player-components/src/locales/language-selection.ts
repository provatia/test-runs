/**
 * The choice of a language among those an interface is shipped in, for a
 * module that runs without a DOM or that loads no locale before it is
 * chosen.
 */
import { lookupTags } from "../accessibility/languages.js";

/**
 * The first of `languages`, in its order, that an interface is shipped in:
 * the one of `shipped` that is among the tags {@link lookupTags} tries for
 * it, ignoring case; `undefined` where no language has one.
 *
 * @example
 * ```ts
 * import { selectLanguage } from "@provatia/player-components/languages";
 *
 * // A browser that prefers Japanese, then the Indonesian of Indonesia.
 * console.log(selectLanguage(["ja", "id-ID"], ["en", "id"])); // "id"
 * ```
 */
export function selectLanguage<Language extends string>(
  languages: readonly string[],
  shipped: readonly Language[],
): Language | undefined {
  for (const tag of languages.flatMap(lookupTags)) {
    const found = shipped.find((language) => language.toLowerCase() === tag);
    if (found !== undefined) {
      return found;
    }
  }
  return undefined;
}
