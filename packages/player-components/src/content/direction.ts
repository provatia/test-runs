/**
 * The scripts written from right to left that a living language uses, and
 * Western Punjabi, of which WebKit on a Mac knows no script.
 */
const RIGHT_TO_LEFT = /^(Adlm|Ara[bn]|Hebr|Mand|Nkoo|Rohg|Syrc|Thaa|pnb)$/;

/**
 * The direction in which `language`, a BCP 47 language tag, is written: that
 * of the script it names, or else of the one it is mostly written in. A
 * language of which the browser knows no script runs from left to right, and
 * so does a tag it takes for none, as it does `x-school`.
 */
export function directionOf(language: string): "ltr" | "rtl" {
  try {
    const locale = new Intl.Locale(language).maximize();
    return RIGHT_TO_LEFT.test(locale.script ?? locale.language) ? "rtl" : "ltr";
  } catch {
    return "ltr";
  }
}
