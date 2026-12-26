import { FRAME } from "@provatia/tokens/parts/frame";
import {
  css,
  type CSSResultOrNative,
  html,
  nothing,
  type TemplateResult,
} from "lit";

import type {
  DisplayChoice,
  DisplayColors,
  DisplayOffer,
} from "../accessibility/display-offer.js";
import { sampleStyles } from "../accessibility/pnp-presentation.js";
import { supportColors } from "../accessibility/support-colors.js";
import { supportedVariant } from "../accessibility/theme-variant.js";
import type { LocaleWith } from "../locales/loaded-words.js";

/** The styles of the choices, which `<provatia-display>` adopts to show them. */
export const DISPLAY_PANEL_STYLES: readonly CSSResultOrNative[] = [
  FRAME,
  css`
    fieldset {
      min-width: 0;
      margin: var(--provatia-semantic-space-gap-small) 0 0;
      padding: 0;
      border: 0;
    }
    legend,
    .forced {
      padding: 0;
      color: var(--provatia-semantic-color-text-muted);
      font-size: var(--provatia-semantic-font-size-small);
    }
    .options {
      display: grid;
      gap: calc(var(--provatia-semantic-space-gap-small) / 2);
      margin-block-start: var(--provatia-semantic-space-gap-small);
    }
    /* Four beside each other, or three where more are offered, and fewer where
       the page's text is large. */
    .sizes {
      grid-template-columns: repeat(
        auto-fit,
        minmax(max(3.5 * var(--provatia-semantic-font-size-small), 20%), 1fr)
      );
    }
    .sizes[data-many] {
      grid-template-columns: repeat(
        auto-fit,
        minmax(max(3.5 * var(--provatia-semantic-font-size-small), 30%), 1fr)
      );
    }
    .colors,
    .letterings {
      grid-template-columns: repeat(
        auto-fit,
        minmax(max(4.8 * var(--provatia-semantic-font-size-small), 30%), 1fr)
      );
    }
    .option {
      display: grid;
      position: relative;
      box-sizing: border-box;
      min-height: var(--provatia-semantic-size-target);
      grid-template-rows: 1fr auto;
      align-items: center;
      justify-items: center;
      padding: calc(var(--provatia-semantic-space-gap-small) / 2);
      border: var(--provatia-semantic-size-border-selected) solid transparent;
      border-radius: var(--provatia-semantic-radius-control);
      font-size: var(--provatia-semantic-font-size-small);
      line-height: var(--provatia-semantic-font-line-height-heading);
      text-align: center;
      cursor: pointer;
    }
    .option:has(:checked) {
      border-color: var(--provatia-semantic-color-selected-border);
    }
    .option input {
      position: absolute;
      opacity: 0;
    }
    .sample {
      font-weight: var(--provatia-semantic-font-weight-strong);
    }
    .colors .option {
      grid-template-rows: auto 1fr;
      align-items: start;
      gap: calc(var(--provatia-semantic-space-gap-small) / 2);
    }
    [data-colors] {
      display: grid;
      box-sizing: border-box;
      width: 100%;
      min-height: var(--provatia-semantic-size-target);
      place-items: center;
      border: var(--provatia-semantic-size-border-default) solid
        var(--provatia-semantic-color-border-default);
      border-radius: var(--provatia-semantic-radius-control);
      font-size: var(--provatia-semantic-font-size-subheading);
    }
    [data-colors="high-contrast"] {
      border: var(--provatia-semantic-size-border-selected) solid currentColor;
    }
    .forced {
      display: none;
      margin: 0;
    }
    @media (forced-colors: active) {
      .option {
        border-color: Canvas;
      }
      .option:has(:checked) {
        border-color: SelectedItem;
      }
      .colors {
        display: none;
      }
      .forced {
        display: block;
      }
    }
  `,
];

/** The colours that the page's theme gives with `offer`'s `colors` at `host`. */
function sampleOf(offer: DisplayOffer, colors: DisplayColors, host: Element) {
  const supports = offer.apply(new Set(), {
    size: 1,
    colors,
    isOwnLettering: false,
  });
  // The rules of the page's theme reach no element of a shadow root.
  let shown = host;
  for (
    let root = shown.getRootNode();
    root instanceof ShadowRoot;
    root = shown.getRootNode()
  ) {
    shown = root.host;
  }
  const themed = document.createElement("div");
  themed.hidden = true;
  const variant = supportedVariant(supports);
  if (variant !== undefined) {
    themed.dataset["provatiaVariant"] = variant;
  }
  shown.before(themed);
  const theme = getComputedStyle(themed);
  const { foreground, background } = supportColors(supports);
  const sample = {
    text:
      foreground ??
      theme.getPropertyValue("--provatia-semantic-color-text-default"),
    background:
      background ??
      theme.getPropertyValue("--provatia-semantic-color-surface-default"),
  };
  themed.remove();
  return sample;
}

/** The rules of the samples of `offer`, in the page's theme around `host`. */
export function samplesOf(offer: DisplayOffer, host: Element): CSSStyleSheet {
  return sampleStyles(
    offer.sizes,
    new Map(
      offer.colors.map((colors) => [colors, sampleOf(offer, colors, host)]),
    ),
  );
}

/** What the choices are rendered from. */
interface DisplayPanelState {
  readonly offer: DisplayOffer;
  readonly choice: DisplayChoice;
  readonly locale: LocaleWith<"display">;
  /** Whether a question is shown, without which the colours alone are offered. */
  readonly isQuestionShown: boolean;
  /** Is told all that is chosen, as the candidate chooses one of the three. */
  readonly onChoose: (choice: DisplayChoice) => void;
}

/** The choices of "Display": a group of radio buttons for each of the three. */
export function displayPanel({
  offer,
  choice,
  locale,
  isQuestionShown,
  onChoose,
}: DisplayPanelState) {
  const words = locale.strings.display;
  const percent = new Intl.NumberFormat(locale.language, {
    style: "percent",
    maximumFractionDigits: 1,
  });
  const sizes = isQuestionShown ? offer.sizes : [];
  const option = (
    group: string,
    chosen: Partial<DisplayChoice>,
    isChosen: boolean,
    name: string,
    sample: TemplateResult | typeof nothing = nothing,
  ) =>
    html`<label class="provatia-frame option">
      <input
        class="provatia-check"
        type="radio"
        name=${group}
        .checked=${isChosen}
        @change=${() => onChoose({ ...choice, ...chosen })}
      />
      ${sample}
      <span>${name}</span>
    </label>`;
  return [
    sizes.length === 0
      ? nothing
      : html`<fieldset>
          <legend>${words.size}</legend>
          <div class="options sizes" ?data-many=${sizes.length > 4}>
            ${sizes.map((size) =>
              option(
                "size",
                { size },
                size === choice.size,
                percent.format(size),
                html`<span class="sample" data-size=${size} aria-hidden="true"
                  >Aa</span
                >`,
              ),
            )}
          </div>
        </fieldset>`,
    offer.colors.length === 0
      ? nothing
      : html`<fieldset>
          <legend>${words.colors}</legend>
          <div class="options colors">
            ${offer.colors.map((colors) =>
              option(
                "colors",
                { colors },
                colors === choice.colors,
                words.colorNames[colors],
                html`<span
                  class="sample"
                  data-colors=${colors}
                  aria-hidden="true"
                  >Aa</span
                >`,
              ),
            )}
          </div>
          <p class="forced"><bdi>${words.forcedColors}</bdi></p>
        </fieldset>`,
    isQuestionShown && offer.hasLettering
      ? html`<fieldset>
          <legend>${words.lettering}</legend>
          <div class="options letterings">
            ${option(
              "lettering",
              { isOwnLettering: false },
              !choice.isOwnLettering,
              words.standardLettering,
            )}
            ${option(
              "lettering",
              { isOwnLettering: true },
              choice.isOwnLettering,
              words.ownLettering,
            )}
          </div>
        </fieldset>`
      : nothing,
  ];
}
