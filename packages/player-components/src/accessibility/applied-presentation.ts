import type { ReactiveElement } from "lit";

import { adoptContentStyles } from "../content/content-styles.js";
import { type ActiveSupports, PRESENTED_SUPPORTS } from "./active-supports.js";
import type { VariantOverride } from "./theme-variant.js";

/**
 * The presentation of content that a candidate's supports ask for, applied to a
 * component that shows content in shadow roots: the variant of the theme that it
 * names, the rules of its own root and of each root of content, and the captions
 * of each video. The code of these loads once a support turned on needs it.
 */
export class AppliedPresentation {
  readonly #component: ReactiveElement;
  /** The variant that the supports name on the component, once one has. */
  #variant: VariantOverride | undefined;
  /** The stylesheets of the component's own styles, as Lit adopted them. */
  #ownSheets: readonly CSSStyleSheet[] | undefined;
  /** Undoes what the support `captions` last did to the videos. */
  #undoCaptions: (() => void) | undefined;
  /** How often a presentation was asked for. */
  #asked = 0;

  constructor(component: ReactiveElement) {
    this.#component = component;
  }

  /**
   * Applies what `supports` ask for to `roots`, the component's own among them
   * where that holds content, whose content is in `language` where it declares
   * one; whether it did, as no other presentation was asked for while the code
   * loaded. Rejects when the code fails to load.
   */
  async apply(
    supports: ActiveSupports,
    roots: readonly ShadowRoot[],
    language: string | undefined,
  ): Promise<boolean> {
    this.#asked += 1;
    const asked = this.#asked;
    const { names, document } = supports;
    const [presentation, captions] = await Promise.all([
      PRESENTED_SUPPORTS.some((name) => names.has(name))
        ? import("./pnp-presentation.js")
        : undefined,
      names.has("captions") || document.prohibited.has("captions")
        ? import("./captions.js")
        : undefined,
    ]);
    if (asked !== this.#asked) {
      return false;
    }
    if (presentation !== undefined) {
      this.#variant ??= new presentation.VariantOverride(this.#component);
    }
    this.#variant?.apply(presentation?.supportedVariant(supports));
    const sheets = presentation?.pnpPresentation(supports);
    const own = this.#component.renderRoot as ShadowRoot;
    // The list of the root itself would take in what is adopted later.
    this.#ownSheets ??= [...own.adoptedStyleSheets];
    own.adoptedStyleSheets = [
      ...this.#ownSheets,
      ...(sheets === undefined ? [] : [sheets.own]),
      ...(sheets !== undefined && roots.includes(own) ? [sheets.content] : []),
    ];
    for (const root of roots.filter((root) => root !== own)) {
      adoptContentStyles(root, sheets?.content);
    }
    this.#undoCaptions?.();
    this.#undoCaptions = document.prohibited.has("captions")
      ? captions?.withholdCaptions(roots)
      : captions?.showCaptions(roots, language);
    return true;
  }
}
