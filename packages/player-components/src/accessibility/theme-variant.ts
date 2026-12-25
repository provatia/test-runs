import type { Variant } from "@provatia/tokens";

import type { ActiveSupports } from "./active-supports.js";
import { supportColors } from "./support-colors.js";

/** The attribute that names the variant of the theme on a host. */
const VARIANT_ATTRIBUTE = "data-provatia-variant";

/**
 * The relative luminance of a colour that stands out from black as much as from
 * white: L where (L + 0.05) / 0.05 is 1.05 / (L + 0.05), the contrast ratios of
 * WCAG 2.2.
 */
const MIDDLE_LUMINANCE = 0.179;

/**
 * The relative luminance, as WCAG 2.2 defines it, of `color`, `#` and three or
 * six hexadecimal digits; that of the middle for a colour the document leaves
 * to the theme.
 */
function luminanceOf(color: string | undefined): number {
  if (color === undefined) {
    return MIDDLE_LUMINANCE;
  }
  const digits = color.slice(1);
  const size = digits.length / 3;
  const [red = 0, green = 0, blue = 0] = [0, 1, 2].map((index) => {
    const channel = digits.slice(index * size, (index + 1) * size);
    const value = Number.parseInt(channel, 16) / (16 ** size - 1);
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

/**
 * The variant of the theme `supports` ask for: high contrast while
 * `high-contrast` is on; the one whose other colours suit those the candidate's
 * document gives the text, the background, or both, light or dark; and the dark
 * variant, of light text on a dark background, while `invert-display-polarity`
 * is on and the document gives neither.
 */
export function supportedVariant(
  supports: ActiveSupports,
): Variant | undefined {
  if (supports.names.has("high-contrast")) {
    return "high-contrast";
  }
  const { foreground, background } = supportColors(supports);
  if (foreground === undefined && background === undefined) {
    return supports.names.has("invert-display-polarity") ? "dark" : undefined;
  }
  return luminanceOf(foreground) > luminanceOf(background) ? "dark" : "light";
}

/**
 * The variant the supports name on a host, in `data-provatia-variant`, over
 * the one the host page names there: while the supports name a variant,
 * the page's is kept, the last it named included, and once they name none
 * the page's is named again.
 */
export class VariantOverride {
  readonly #host: Element;
  /** The variant the supports name, while they name one. */
  #named: Variant | undefined;
  /**
   * The variant the page named, `null` for none, while the supports name
   * one.
   */
  #pageVariant: string | null = null;

  /**
   * The override of the variant on `host`, which names none until it is
   * applied.
   */
  constructor(host: Element) {
    this.#host = host;
  }

  /**
   * Names `variant` on the host, or, for `undefined`, the variant the page
   * named, unless the page has named another since the supports did.
   */
  apply(variant: Variant | undefined): void {
    const shown = this.#host.getAttribute(VARIANT_ATTRIBUTE);
    if (this.#named === undefined || shown !== this.#named) {
      if (variant === undefined) {
        this.#named = undefined;
        return;
      }
      this.#pageVariant = shown;
    }
    if (variant !== undefined) {
      this.#host.setAttribute(VARIANT_ATTRIBUTE, variant);
    } else if (this.#pageVariant === null) {
      this.#host.removeAttribute(VARIANT_ATTRIBUTE);
    } else {
      this.#host.setAttribute(VARIANT_ATTRIBUTE, this.#pageVariant);
    }
    this.#named = variant;
  }
}
