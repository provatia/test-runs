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
 * those of `text-appearance`, which it exchanges where it gives none itself.
 */
export function supportColors(supports: ActiveSupports): {
  readonly foreground: string | undefined;
  readonly background: string | undefined;
} {
  const appearance = elementOf(supports, "text-appearance");
  const text = colorOf(childText(appearance, "font-color"));
  const ground = colorOf(childText(appearance, "background-color"));
  if (!supports.names.has("invert-display-polarity")) {
    return { foreground: text, background: ground };
  }
  const polarity = elementOf(supports, "invert-display-polarity");
  const foreground = colorOf(polarity?.getAttribute("foreground"));
  const background = colorOf(polarity?.getAttribute("background"));
  return foreground === undefined && background === undefined
    ? { foreground: ground, background: text }
    : { foreground: foreground ?? text, background: background ?? ground };
}
