import type { Variant } from "@provatia/tokens";

import type { ActiveSupports } from "./active-supports.js";
import { supportColors } from "./support-colors.js";

/** The attribute that names the variant of the theme on a host. */
const VARIANT_ATTRIBUTE = "data-provatia-variant";

/** How light `color` is, `#` and three or six hexadecimal digits: 0 to 1. */
function lightness(color: string): number {
  const digits = color.slice(1);
  const size = digits.length / 3;
  const [red = 0, green = 0, blue = 0] = [0, 1, 2].map((index) => {
    const channel = digits.slice(index * size, (index + 1) * size);
    return Number.parseInt(channel, 16) / (16 ** size - 1);
  });
  // The weights of relative luminance in WCAG 2.2.
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

/**
 * The variant of the theme `supports` ask for: high contrast while
 * `high-contrast` is on; the one whose other colours suit the text and the
 * background that the candidate's document gives, light or dark; and the dark
 * variant, of light text on a dark background, while `invert-display-polarity`
 * is on without colours of its own.
 *
 * @example
 * ```ts
 * import { NO_SUPPORTS, supportedVariant } from "@provatia/player-components";
 *
 * const highContrast = { ...NO_SUPPORTS, names: new Set(["high-contrast"]) };
 * console.log(supportedVariant(highContrast)); // "high-contrast"
 * ```
 */
export function supportedVariant(
  supports: ActiveSupports,
): Variant | undefined {
  if (supports.names.has("high-contrast")) {
    return "high-contrast";
  }
  const { foreground: text, background } = supportColors(supports);
  if (text !== undefined && background !== undefined) {
    return lightness(text) > lightness(background) ? "dark" : "light";
  }
  return supports.names.has("invert-display-polarity") &&
    text === undefined &&
    background === undefined
    ? "dark"
    : undefined;
}

/**
 * The stylesheet that gives a host around the item renderer the colours of its
 * own that the candidate's PNP document gives, once its code has loaded;
 * `undefined` where the supports turned on ask for none.
 *
 * @example
 * ```ts
 * import { NO_SUPPORTS, supportedColors } from "@provatia/player-components";
 *
 * console.log(await supportedColors(NO_SUPPORTS)); // undefined
 * ```
 */
export async function supportedColors(
  supports: ActiveSupports,
): Promise<CSSStyleSheet | undefined> {
  return supports.names.has("text-appearance") ||
    supports.names.has("invert-display-polarity")
    ? (await import("./pnp-presentation.js")).surroundingColors(supports)
    : undefined;
}

/**
 * The variant the supports name on a host, in `data-provatia-variant`, over
 * the one the host page names there: while the supports name a variant,
 * the page's is kept, the last it named included, and once they name none
 * the page's is named again.
 *
 * @example
 * ```ts
 * import { VariantOverride } from "@provatia/player-components";
 *
 * const player = document.createElement("div");
 * const override = new VariantOverride(player);
 * override.apply("high-contrast");
 * override.apply(undefined);
 * console.log(player.hasAttribute("data-provatia-variant")); // false
 * ```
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
