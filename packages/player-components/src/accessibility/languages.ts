import { lookupTags } from "../locales/language-selection.js";

/**
 * The language that `element` of a QTI or PNP document states, in `xml:lang`
 * or, without one, in `lang`.
 */
export function declaredLanguage(element: Element): string | undefined {
  return (
    element.getAttribute("xml:lang") ??
    element.getAttribute("lang") ??
    undefined
  );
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
