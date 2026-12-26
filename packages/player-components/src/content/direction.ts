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
 * The direction in which `language`, a BCP 47 language tag, is written: that
 * of the script it names, or else of the one it is mostly written in. A
 * language of which the browser knows no script runs from left to right, and
 * so does a tag it takes for none, as it does `x-school`.
 */
export function directionOf(language: string): "ltr" | "rtl" {
  try {
    const { language: primary, script } = new Intl.Locale(language).maximize();
    // WebKit on a Mac knows no script of Western Punjabi.
    return RIGHT_TO_LEFT.has(script ?? (primary === "pnb" ? "Arab" : ""))
      ? "rtl"
      : "ltr";
  } catch {
    return "ltr";
  }
}
