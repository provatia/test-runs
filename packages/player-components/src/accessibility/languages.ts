/** The XML namespace, of the `xml:lang` attribute. */
const XML_NAMESPACE = "http://www.w3.org/XML/1998/namespace";

/** The language `element` of a QTI or PNP document declares in `xml:lang`. */
export function declaredLanguage(element: Element): string | undefined {
  return element.getAttributeNS(XML_NAMESPACE, "lang") ?? undefined;
}

/**
 * The locale of `language`, the tag of a text, or `undefined` where `Intl`
 * takes it for none, as it does the `x-school` that content may state.
 */
export function localeOf(language: string): Intl.Locale | undefined {
  try {
    return new Intl.Locale(language);
  } catch {
    return undefined;
  }
}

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
 * Whether the language tag `tag` names `language`, as the Lookup scheme of
 * {@link lookupTags} finds it for the range `language`, ignoring case.
 */
export function isLanguage(tag: string, language: string): boolean {
  return lookupTags(language).includes(tag.toLowerCase());
}

/**
 * The language of the text of `node`, as a BCP 47 language tag: the
 * `lang` of the nearest element of its tree, itself included, that has
 * one, or of its tree's host; `undefined` where none has one, and for the
 * empty `lang` of a page that states its language unknown.
 */
export function languageOf(node: Node): string | undefined {
  for (
    let at: Node | null = node;
    at !== null;
    at = at instanceof ShadowRoot ? at.host : at.parentNode
  ) {
    const language = at instanceof Element ? at.getAttribute("lang") : null;
    if (language !== null) {
      return language === "" ? undefined : language;
    }
  }
  return undefined;
}
