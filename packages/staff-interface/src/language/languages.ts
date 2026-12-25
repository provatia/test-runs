/** The languages to choose from, by their names. */
import { useMemo } from "react";

import type { FieldOption } from "../components/index.ts";
import { useLanguage } from "../locales/localization.tsx";

/** The letters of the codes of languages. */
const LETTERS = Array.from("abcdefghijklmnopqrstuvwxyz");

/**
 * The languages with a code of two letters in ISO 639 that the browser has a
 * name for in `shown`, by that name. A code that another has replaced, as
 * `id` has `in`, is left out, and so is the second of one name, as Chromium
 * calls Twi what it calls Akan.
 */
function languageOptions(shown: string): readonly FieldOption<string>[] {
  const names = new Intl.DisplayNames(shown, {
    type: "language",
    fallback: "none",
  });
  const byName = new Map<string, string>();
  for (const code of LETTERS.flatMap((first) =>
    LETTERS.map((second) => first + second),
  )) {
    const name = names.of(code);
    if (
      name !== undefined &&
      !byName.has(name) &&
      Intl.getCanonicalLocales(code)[0] === code
    ) {
      byName.set(name, code);
    }
  }
  return [...byName]
    .map(([label, value]) => ({ label, value }))
    .sort((one, other) => one.label.localeCompare(other.label, shown));
}

/**
 * The name of the language `tag` in `shown`, or `tag` where it is one of
 * private use, as `x-school` is, which `Intl` takes for none.
 */
export function languageName(tag: string, shown: string): string {
  try {
    return new Intl.DisplayNames(shown, { type: "language" }).of(tag) ?? tag;
  } catch {
    return tag;
  }
}

/** The languages to choose from, among them `value`. */
export function useLanguageOptions(
  value: string,
): readonly FieldOption<string>[] {
  const shown = useLanguage();
  return useMemo(() => {
    const options = languageOptions(shown);
    // An imported document may name a region too, as `en-GB` does.
    return options.some((language) => language.value === value)
      ? options
      : [{ value, label: languageName(value, shown) }, ...options];
  }, [shown, value]);
}

/** The sign languages `names`, each after its code, in the order of `shown`. */
export function signLanguageOptions(
  names: readonly (readonly [string, string])[],
  shown: string,
): readonly FieldOption<string>[] {
  return names
    .map(([value, label]) => ({ label, value }))
    .sort((one, other) => one.label.localeCompare(other.label, shown));
}
