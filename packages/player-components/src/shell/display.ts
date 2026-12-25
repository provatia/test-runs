import { BUTTON } from "@provatia/tokens/parts/button";
import { FLOATING } from "@provatia/tokens/parts/floating";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { moveFocus } from "@provatia/tokens/presses";
import { adoptStyles, css, html, LitElement, nothing } from "lit";

import type {
  DisplayChoice,
  DisplayOffer,
} from "../accessibility/display-offer.js";
import { LoadedWords } from "../locales/loaded-words.js";
import type { DisplayStrings } from "../locales/locale.js";
import type { ShippedWords } from "../locales/selection.js";
import { AGAIN_MILLISECONDS, QUICK_MILLISECONDS } from "./waits.js";
import { WordedElement } from "./worded-element.js";

const DISPLAY_WORDS: ShippedWords<DisplayStrings> = {
  en: async () =>
    (await import("../locales/display-english.js")).ENGLISH_DISPLAY,
  id: async () =>
    (await import("../locales/display-indonesian.js")).INDONESIAN_DISPLAY,
};

/** The choices of the control, once their code has loaded. */
let panel: typeof import("./display-panel.js") | undefined;

/**
 * Loads the choices that `<provatia-display>` opens with, which a host does once
 * the first question is shown, so that they are there without a connection.
 */
export async function loadDisplayPanel(): Promise<void> {
  panel = await import("./display-panel.js");
}

/**
 * The candidate chose a size, colours, or a font: dispatched by a
 * `<provatia-display>`, it bubbles to the host, which gives the components the
 * supports that its `DisplayOffer` turns on for the choice.
 */
export class ChooseDisplayEvent extends Event {
  static readonly type = "provatia-choose-display";

  /** All that is chosen now. */
  readonly choice: DisplayChoice;

  constructor(choice: DisplayChoice) {
    super(ChooseDisplayEvent.type, { bubbles: true, composed: true });
    this.choice = choice;
  }
}

/** Whether `event`, a press in a modal dialog, is on the page around its box. */
function isBeside({ target, currentTarget, clientX, clientY }: MouseEvent) {
  if (target !== currentTarget || !(target instanceof Element)) {
    return false;
  }
  const { left, right, top, bottom } = target.getBoundingClientRect();
  return clientX < left || clientX > right || clientY < top || clientY > bottom;
}

/**
 * The control in which a candidate chooses the size, the colours, and the font
 * of the question that `offer` holds. It opens over the player, beside the
 * question on a wide screen and under it on a phone, and each choice dispatches
 * a `ChooseDisplayEvent`, which the host applies and gives back as `choice`,
 * while the control stays open. Escape, its own button, and a press beside it
 * close it, and the focus returns to where it was opened. It delegates the focus
 * to its button, so that it is one control of a `<provatia-toolbar>`.
 *
 * The code of the choices loads as it is first opened, unless the host has
 * loaded it with `loadDisplayPanel`. Where that takes more than a second, or
 * fails, it says so, and they come by themselves.
 *
 * @example
 * ```ts
 * import { initialSupports, loadLocale } from "@provatia/player-components";
 * import { DisplayOffer } from "@provatia/player-components/supports";
 *
 * const supports = { active: [], offered: ["text-appearance"], prohibited: [] };
 * const { names, document: pnp } = initialSupports(supports, undefined);
 * const display = document.createElement("provatia-display");
 * display.locale = await loadLocale(["en"]);
 * display.offer = new DisplayOffer(supports, pnp);
 * display.addEventListener("provatia-choose-display", ({ choice }) => {
 *   display.choice = choice;
 *   console.log(display.offer?.apply(names, choice));
 * });
 * document.body.append(display);
 * ```
 */
export class ProvatiaDisplay extends WordedElement<"display"> {
  static override shadowRootOptions: ShadowRootInit = {
    ...LitElement.shadowRootOptions,
    delegatesFocus: true,
  };

  static override properties = {
    offer: { attribute: false },
    choice: { attribute: false },
    isQuestionShown: { attribute: false },
  };

  static override styles = [
    FOCUS,
    BUTTON,
    FLOATING,
    css`
      :host {
        display: inline-block;
        color: var(--provatia-semantic-color-text-default);
        font-family: var(--provatia-semantic-font-family-body);
        font-size: var(--provatia-semantic-font-size-body);
        line-height: var(--provatia-semantic-font-line-height-body);
      }
      /* Under the toolbar, and beside the question from 1280 pixels on. */
      [part="panel"] {
        box-sizing: border-box;
        inset-block: calc(
            var(--provatia-semantic-size-target) + 2 *
              var(--provatia-semantic-space-gap-small)
          )
          auto;
        inset-inline: var(--provatia-semantic-space-inset-region) auto;
        width: calc(
          var(--provatia-semantic-size-column) - 3 *
            var(--provatia-semantic-space-inset-control-wide)
        );
        max-width: calc(100% - 2 * var(--provatia-semantic-space-inset-region));
        max-height: calc(
          100% - var(--provatia-semantic-size-target) - 3 *
            var(--provatia-semantic-space-gap-small)
        );
        margin: 0;
        padding: var(--provatia-semantic-space-gap-medium);
        overflow-y: auto;
        overscroll-behavior: contain;
      }
      [part="panel"]::backdrop {
        background: transparent;
      }
      /* A phone on its side has room beside it alone. */
      @media (height < 30rem) {
        [part="panel"] {
          inset-block-start: var(--provatia-semantic-space-gap-small);
          max-height: calc(100% - 2 * var(--provatia-semantic-space-gap-small));
        }
      }
      /* A phone held upright has room above it alone. */
      @media (width < 48rem) and (orientation: portrait) {
        [part="panel"] {
          inset: auto 0 0;
          width: 100%;
          max-width: none;
          max-height: 60%;
          padding-inline: var(--provatia-semantic-space-inset-region);
          border-width: var(--provatia-semantic-size-border-default) 0 0;
          border-end-start-radius: 0;
          border-end-end-radius: 0;
        }
      }
      .head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: var(--provatia-semantic-space-gap-small);
      }
      h2 {
        margin: 0;
        font-size: inherit;
        font-weight: var(--provatia-semantic-font-weight-heading);
      }
      [role="status"] {
        margin: 0;
      }
    `,
  ];

  /** What the candidate may choose; nothing is shown without it. */
  declare offer: DisplayOffer | undefined;

  /** What is chosen, or `undefined` for what the offer gives. */
  declare choice: DisplayChoice | undefined;

  /** Whether a question is shown, without which the colours alone are offered. */
  declare isQuestionShown: boolean;

  protected readonly words = new LoadedWords(this, "display", DISPLAY_WORDS);

  /** The choices, once the candidate has opened the control. */
  #choices: typeof panel;
  /** Whether the candidate waits for the choices, and has been told so. */
  #isLate = false;
  /** Whether the choices are being asked for. */
  #isAsking = false;

  constructor() {
    super();
    this.offer = undefined;
    this.choice = undefined;
    this.isQuestionShown = true;
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.#dialog?.close();
  }

  get #dialog(): HTMLDialogElement | null {
    return this.renderRoot.querySelector("dialog");
  }

  /** Opens the control, with its choices where they have loaded. */
  async #open(): Promise<void> {
    if (panel === undefined) {
      void this.#load();
    } else {
      await this.#showChoices();
    }
    // Where a pressed button takes no focus, as in Safari, none would return.
    this.focus();
    moveFocus(() => {
      this.#dialog?.showModal();
      this.#focusChosen();
    });
  }

  /** Moves the focus to what is chosen first of the choices, if they are shown. */
  #focusChosen(): void {
    this.renderRoot.querySelector<HTMLElement>("input:checked")?.focus();
  }

  #close(): void {
    moveFocus(() => this.#dialog?.close());
  }

  /** Loads the choices, and asks again while the control stands open. */
  async #load(): Promise<void> {
    if (this.#isAsking) {
      return;
    }
    this.#isAsking = true;
    const tell = () => {
      this.#isLate = true;
      this.requestUpdate();
    };
    const late = setTimeout(tell, QUICK_MILLISECONDS);
    do {
      try {
        await loadDisplayPanel();
      } catch {
        tell();
        await new Promise((again) => {
          setTimeout(again, AGAIN_MILLISECONDS);
        });
      }
    } while (panel === undefined && this.#dialog?.open === true);
    clearTimeout(late);
    this.#isAsking = false;
    this.#isLate = false;
    await this.#showChoices();
    if (this.#dialog?.open === true) {
      moveFocus(() => this.#focusChosen());
    }
  }

  /** Renders the choices, in the colours that the page's theme has now. */
  async #showChoices(): Promise<void> {
    const { offer } = this;
    if (panel !== undefined && offer !== undefined) {
      adoptStyles(this.renderRoot as ShadowRoot, [
        ...ProvatiaDisplay.elementStyles,
        ...panel.DISPLAY_PANEL_STYLES,
        panel.samplesOf(offer, this),
      ]);
      this.#choices = panel;
    }
    this.requestUpdate();
    await this.updateComplete;
  }

  protected override render() {
    const { offer, localeShown: locale } = this;
    if (offer === undefined || locale === undefined) {
      return nothing;
    }
    const words = locale.strings.display;
    return html`<button
        part="open"
        class="provatia-button"
        lang=${locale.language}
        aria-haspopup="dialog"
        @click=${() => void this.#open()}
      >
        ${words.name}
      </button>
      <dialog
        part="panel"
        class="provatia-floating"
        lang=${locale.language}
        aria-labelledby="name"
        @keydown=${(event: KeyboardEvent) => {
          // The keys of the dialog are not those of a toolbar around it.
          event.stopPropagation();
        }}
        @click=${(event: MouseEvent) => {
          if (isBeside(event)) {
            this.#close();
          }
        }}
      >
        <div class="head">
          <h2 id="name">${words.name}</h2>
          <button
            part="close"
            class="provatia-button"
            data-variant="text"
            @click=${() => this.#close()}
          >
            ${words.close}
          </button>
        </div>
        <p role="status">
          ${this.#isLate ? html`<bdi>${words.late}</bdi>` : nothing}
        </p>
        ${this.#choices?.displayPanel({
          offer,
          choice: this.choice ?? offer.given,
          locale,
          isQuestionShown: this.isQuestionShown,
          onChoose: (choice) => {
            this.dispatchEvent(new ChooseDisplayEvent(choice));
          },
        })}
      </dialog>`;
  }
}

customElements.define("provatia-display", ProvatiaDisplay);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-display": ProvatiaDisplay;
  }
  interface HTMLElementEventMap {
    "provatia-choose-display": ChooseDisplayEvent;
  }
}
