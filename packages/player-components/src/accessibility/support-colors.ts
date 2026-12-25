import { type ActiveSupports, elementOf } from "./active-supports.js";
import { childText } from "./pnp-document.js";

/**
 * The colour `text` gives, where it is `#` followed by three or six
 * hexadecimal digits, the form the kernel accepts in a PNP document; none
 * for any other text, which would otherwise reach the rules of CSS that the
 * presentation builds from it.
 */
export function colorOf(text: string | null | undefined): string | undefined {
  return text != null && /^#(?:[0-9a-f]{3}|[0-9a-f]{6})$/iu.test(text)
    ? text
    : undefined;
}

/**
 * The colours the candidate's document gives the text and its background, each
 * where a support turned on gives it: those of `invert-display-polarity` over
 * those of `text-appearance`.
 */
export function supportColors(supports: ActiveSupports): {
  readonly foreground: string | undefined;
  readonly background: string | undefined;
} {
  const polarity = elementOf(supports, "invert-display-polarity");
  const appearance = elementOf(supports, "text-appearance");
  return {
    foreground:
      colorOf(polarity?.getAttribute("foreground")) ??
      colorOf(childText(appearance, "font-color")),
    background:
      colorOf(polarity?.getAttribute("background")) ??
      colorOf(childText(appearance, "background-color")),
  };
}
