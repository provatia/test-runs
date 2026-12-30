/**
 * The choice of a language among those an interface is shipped in, for a
 * module that runs without a DOM or that loads no locale before it is
 * chosen.
 */

/**
 * The tags the Lookup scheme of RFC 4647, section 3.4, tries for the
 * language range `range`, in lower case, from the longest: the range, then
 * the range truncated from its end one subtag at a time, a single-character
 * subtag together with the subtag after it.
 */
export function lookupTags(range: string): string[] {
  const subtags = range.toLowerCase().split("-");
  const tags: string[] = [];
  while (subtags.length > 0) {
    tags.push(subtags.join("-"));
    subtags.pop();
    if (subtags.at(-1)?.length === 1) {
      subtags.pop();
    }
  }
  return tags;
}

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
