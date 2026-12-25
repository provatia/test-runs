import type { Supports } from "@provatia/kernel-client";

import { type ActiveSupports, elementOf } from "./active-supports.js";
import { PNP_NAMESPACE, type PnpDocument } from "./pnp-document.js";
import { zoomOf } from "./pnp-presentation.js";
import { supportColors } from "./support-colors.js";
import { DEFAULT_FONT_SIZE, textSettings } from "./text-settings.js";

/** The supports whose settings the candidate chooses in "Display". */
const DISPLAY_SUPPORTS = [
  "magnification",
  "text-appearance",
  "high-contrast",
  "invert-display-polarity",
] as const;

type DisplaySupport = (typeof DISPLAY_SUPPORTS)[number];

/**
 * The sizes offered with either support of the size, and those that
 * `magnification` adds, as multiples of the theme's (QTI 3 Best Practices and
 * Implementation Guide, section 5.2.9.6).
 */
const SIZES = [1, 1.25, 1.5, 2];
const MAGNIFIED_SIZES = [3, 4];

/**
 * The colours of the text and of its background that `text-appearance` brings
 * besides the variants of the theme, each pair with a contrast of at least 7:1
 * (section 5.2.9.7.1 of the guide).
 */
const COLOR_PAIRS = {
  "yellow-on-blue": { text: "#FBEB5B", background: "#000080" },
  "black-on-cream": { text: "#000000", background: "#FFFACD" },
} as const;

/**
 * Colours offered in "Display", by name: those without a support, two variants
 * of the theme, two pairs, and those that the candidate's document gives.
 */
export type DisplayColors =
  "standard" | "high-contrast" | "dark" | keyof typeof COLOR_PAIRS | "own";

/** What a candidate chose in "Display". */
export interface DisplayChoice {
  /** The size, as a multiple of the theme's. */
  readonly size: number;
  readonly colors: DisplayColors;
  /** Whether the fonts and the spacing are those of the candidate's document. */
  readonly isOwnLettering: boolean;
}

/** The children of `text-appearance` that give a size or a colour. */
const SIZE_AND_COLORS = new Set([
  "font-size",
  "font-color",
  "background-color",
]);

/** Whether `text-appearance`, `appearance`, gives fonts or spacing. */
function hasLettering(appearance: Element | undefined): boolean {
  if (appearance === undefined) {
    return false;
  }
  const settings = textSettings(appearance);
  return (
    settings.fontNames.length > 0 ||
    settings.uniformFontSizing ||
    [
      settings.genericFontFace,
      settings.lineHeight,
      settings.letterSpacing,
      settings.wordSpacing,
    ].some((given) => given !== undefined)
  );
}

/**
 * The size of the text with `supports`, as a multiple of the theme's; that of
 * what is no text where the document magnifies that alone.
 */
function sizeOf(supports: ActiveSupports): number {
  const appearance = elementOf(supports, "text-appearance");
  const zoom =
    zoomOf(supports, "all-content") ??
    zoomOf(supports, "text") ??
    zoomOf(supports, "non-text") ??
    1;
  return zoom * (appearance === undefined ? 1 : textSettings(appearance).scale);
}

/** Whether `supports` give the text a colour or a background. */
function givesColors(supports: ActiveSupports): boolean {
  const { foreground, background } = supportColors(supports);
  return foreground !== undefined || background !== undefined;
}

/** An element of a PNP document, `name`, that holds `children`. */
function pnpElement(name: string, ...children: (Node | string)[]): Element {
  const element = document.createElementNS(PNP_NAMESPACE, name);
  element.append(...children);
  return element;
}

/**
 * What the control "Display" offers a candidate, and the supports that a choice
 * in it turns on: the sizes, the colours, and the fonts and spacing of the
 * supports `magnification`, `text-appearance`, `high-contrast`, and
 * `invert-display-polarity`, of which the candidate's document need name no
 * more than one.
 *
 * @example
 * ```ts
 * import { initialSupports } from "@provatia/player-components";
 * import { DisplayOffer } from "@provatia/player-components/supports";
 *
 * const supports = { active: [], offered: ["high-contrast"], prohibited: [] };
 * const { names, document } = initialSupports(supports, undefined);
 * const offer = new DisplayOffer(supports, document);
 * console.log(offer.colors); // ["standard", "high-contrast"]
 * const chosen = offer.apply(names, { ...offer.given, colors: "high-contrast" });
 * console.log(chosen.names.has("high-contrast")); // true
 * ```
 */
export class DisplayOffer {
  /** The sizes, from the smallest; none where no support changes them. */
  readonly sizes: readonly number[] = [];
  /** The colours; none where no support changes them. */
  readonly colors: readonly DisplayColors[] = [];
  /** Whether the candidate's document gives the text fonts or spacing. */
  readonly hasLettering: boolean = false;
  /** What is chosen at first: what the document turns on. */
  readonly given: DisplayChoice;
  readonly #document: PnpDocument;
  /** Those of the supports that the document activates or offers. */
  readonly #named: ReadonlySet<string>;
  /** The size that the document gives, and the supports that give it. */
  readonly #ownSize: ActiveSupports;
  /** The supports that give the document's own colours, where it has any. */
  readonly #ownColors: ActiveSupports | undefined;

  /**
   * What the document `document` of a candidate offers, whose supports the
   * kernel names in `supports`.
   */
  constructor(supports: Supports, document: PnpDocument) {
    const on = (names: readonly string[]): ActiveSupports => ({
      names: new Set(DISPLAY_SUPPORTS.filter((name) => names.includes(name))),
      document,
    });
    const active = on(supports.active);
    const named = on([...supports.active, ...supports.offered]);
    this.#document = document;
    this.#named = named.names;
    this.#ownSize = sizeOf(active) === 1 ? named : active;
    this.#ownColors = [
      active,
      ...[...named.names].map((name) => on([name])),
    ].find(givesColors);

    const isTextOffered = named.names.has("text-appearance");
    const appearance = elementOf(named, "text-appearance");
    if (isTextOffered || named.names.has("magnification")) {
      this.sizes = [
        ...new Set([
          ...SIZES,
          ...(named.names.has("magnification") ? MAGNIFIED_SIZES : []),
          sizeOf(this.#ownSize),
        ]),
      ].sort((one, other) => one - other);
    }
    const brings = (name: DisplaySupport) =>
      named.names.has(name) ||
      (isTextOffered && !document.prohibited.has(name));
    const colors: DisplayColors[] = [
      ...(brings("high-contrast") ? (["high-contrast"] as const) : []),
      ...(brings("invert-display-polarity") ? (["dark"] as const) : []),
      ...(isTextOffered
        ? (Object.keys(COLOR_PAIRS) as (keyof typeof COLOR_PAIRS)[])
        : []),
      ...(this.#ownColors === undefined ? [] : (["own"] as const)),
    ];
    if (colors.length > 0) {
      this.colors = ["standard", ...colors];
    }
    this.hasLettering = hasLettering(appearance);
    this.given = {
      size: sizeOf(active),
      colors: givesColors(active)
        ? "own"
        : active.names.has("high-contrast")
          ? "high-contrast"
          : active.names.has("invert-display-polarity")
            ? "dark"
            : "standard",
      isOwnLettering: this.hasLettering && active.names.has("text-appearance"),
    };
  }

  /**
   * The supports `names` with `choice` in the place of the document's own size,
   * colours, and fonts, as a document that gives what was chosen.
   */
  apply(names: ReadonlySet<string>, choice: DisplayChoice): ActiveSupports {
    const { elements } = this.#document;
    const appearance = [...(elements.get("text-appearance")?.children ?? [])];
    const chosen = new Map<DisplaySupport, Element>();
    const text = choice.isOwnLettering
      ? appearance.filter((child) => !SIZE_AND_COLORS.has(child.localName))
      : [];

    if (choice.size === sizeOf(this.#ownSize)) {
      const magnification = elementOf(this.#ownSize, "magnification");
      if (magnification !== undefined) {
        chosen.set("magnification", magnification);
      }
      if (this.#ownSize.names.has("text-appearance")) {
        text.push(
          ...appearance.filter((child) => child.localName === "font-size"),
        );
      }
    } else if (choice.size !== 1) {
      if (this.#named.has("magnification")) {
        chosen.set("magnification", this.#magnifiedTo(choice.size));
      } else {
        text.push(
          pnpElement("font-size", String(DEFAULT_FONT_SIZE * choice.size)),
        );
      }
    }

    switch (choice.colors) {
      case "standard":
        break;
      case "high-contrast":
        chosen.set("high-contrast", pnpElement("high-contrast"));
        break;
      case "dark":
        chosen.set(
          "invert-display-polarity",
          pnpElement("invert-display-polarity"),
        );
        break;
      case "own":
        if (this.#ownColors?.names.has("text-appearance") === true) {
          text.push(
            ...appearance.filter((child) => child.localName.endsWith("-color")),
          );
        }
        for (const name of [
          "high-contrast",
          "invert-display-polarity",
        ] as const) {
          if (this.#ownColors?.names.has(name) === true) {
            chosen.set(name, elements.get(name) ?? pnpElement(name));
          }
        }
        break;
      default: {
        const pair = COLOR_PAIRS[choice.colors];
        text.push(
          pnpElement("background-color", pair.background),
          pnpElement("font-color", pair.text),
        );
      }
    }
    if (text.length > 0) {
      chosen.set(
        "text-appearance",
        pnpElement(
          "text-appearance",
          ...text.map((child) => child.cloneNode(true)),
        ),
      );
    }

    const on = new Set(names);
    for (const name of DISPLAY_SUPPORTS) {
      on.delete(name);
    }
    return {
      names: new Set([...on, ...chosen.keys()]),
      document: {
        ...this.#document,
        elements: new Map([...elements, ...chosen]),
      },
    };
  }

  /**
   * The `magnification` that shows at `size` what the document's magnifies, or
   * all content where it names none.
   */
  #magnifiedTo(size: number): Element {
    const kinds = [
      ...(this.#document.elements.get("magnification")?.children ?? []),
    ].map((child) => pnpElement(child.localName));
    const magnified = kinds.length === 0 ? [pnpElement("all-content")] : kinds;
    for (const kind of magnified) {
      kind.setAttribute("zoom-amount", String(size));
    }
    return pnpElement("magnification", ...magnified);
  }
}
