/** The scripts written from right to left that a living language uses. */
const RIGHT_TO_LEFT = new Set([
  "Adlm",
  "Arab",
  "Aran",
  "Hebr",
  "Mand",
  "Nkoo",
  "Rohg",
  "Syrc",
  "Thaa",
]);

/**
 * The locale of `language`, the tag of a text, or `undefined` where `Intl`
 * takes it for none, as it does the `x-school` that an imported item may
 * state.
 */
export function localeOf(language: string): Intl.Locale | undefined {
  try {
    return new Intl.Locale(language);
  } catch {
    return undefined;
  }
}

/** The direction in which `language`, a BCP 47 tag, is written. */
export function directionOf(language: string): "ltr" | "rtl" {
  const { script = "" } = localeOf(language)?.maximize() ?? {};
  return RIGHT_TO_LEFT.has(script) ? "rtl" : "ltr";
}
