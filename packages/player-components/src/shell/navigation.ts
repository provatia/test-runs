import { BACK } from "@provatia/tokens/icons";
import { ICON } from "@provatia/tokens/parts/icon";
import type { AvailableMoves } from "@provatia/kernel-client";
import { BUTTON } from "@provatia/tokens/parts/button";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { css, html, nothing } from "lit";

import { CheckAnswersEvent, NavigateEvent } from "../events.js";
import { LocalizedElement } from "../localized-element.js";

/**
 * The moves between questions: back, on, and, where no question follows, to
 * the page that comes before the end, each as the kernel reports it
 * available, and the way on in a linear part also while the kernel holds it
 * back. In a test part navigated in linear mode, which has no list of
 * questions to leave from, the end is offered beside the next question too. A
 * control dispatches a `NavigateEvent` or a `CheckAnswersEvent`, and the host
 * does what it asks. What the host places in the navigation, such as a
 * `<provatia-progress>`, stands between the two.
 *
 * @example
 * ```ts
 * import { loadLocale } from "@provatia/player-components";
 *
 * const navigation = document.createElement("provatia-navigation");
 * navigation.locale = await loadLocale(["en"]);
 * navigation.moves = {
 *   next: true,
 *   previous: false,
 *   items: [],
 *   answered: [],
 *   chosen_labels: {},
 *   without_interaction: [],
 *   closed_unanswered: [],
 *   end_test_part: false,
 *   end_test: true,
 *   next_submits: false,
 *   next_needs_response: false,
 *   next_ends_test: false,
 * };
 * navigation.addEventListener("provatia-navigate", (event) => {
 *   navigation.busy = true;
 *   console.log(event.move);
 * });
 * document.body.append(navigation);
 * ```
 */
export class ProvatiaNavigation extends LocalizedElement {
  static override properties = {
    moves: { attribute: false },
    busy: { type: Boolean, reflect: true },
  };

  static override styles = [
    FOCUS,
    BUTTON,
    ICON,
    css`
      :host {
        display: block;
        container-type: inline-size;
        font-family: var(--provatia-semantic-font-family-body);
        font-size: var(--provatia-semantic-font-size-body);
        line-height: var(--provatia-semantic-font-line-height-body);
      }
      nav {
        display: flex;
        position: relative;
        align-items: center;
        justify-content: space-between;
        gap: var(--provatia-semantic-space-gap-small);
      }
      /* Two sides as wide as each other keep what stands between them in the
         middle, and the next move in its place where there is no way back. */
      .side {
        display: flex;
        flex: 1 1 0;
        min-width: max-content;
      }
      .side:last-child {
        justify-content: flex-end;
      }
      .provatia-icon {
        display: none;
        stroke-width: 2;
      }
      .provatia-icon:dir(rtl) {
        transform: scaleX(-1);
      }
      ::slotted(*) {
        min-width: 0;
      }
      /* Where the words do not fit beside the rest, an arrow says the way
         back, and what stands between the sides takes the room they leave. */
      @container (width < 27rem) {
        .side {
          flex: none;
        }
        ::slotted(*) {
          flex: 1;
        }
        .side:last-child > .provatia-button {
          padding-inline: var(--provatia-semantic-space-inset-control);
        }
        [part="previous"] {
          padding-inline: 0;
        }
        .provatia-icon {
          display: block;
        }
        .word {
          display: none;
        }
      }
    `,
  ];

  /** The moves the kernel reports as available. */
  declare moves: AvailableMoves | undefined;

  /**
   * Whether no move can be asked for now, as while one is in progress or
   * the attempt is suspended. The controls stay focusable meanwhile, so
   * that the one the candidate activated keeps the focus, and activating
   * any of them does nothing.
   */
  declare busy: boolean;

  constructor() {
    super();
    this.moves = undefined;
    this.busy = false;
  }

  /** Dispatches `event`, the candidate's request, unless a move is in progress. */
  #ask(event: Event): void {
    if (!this.busy) {
      this.dispatchEvent(event);
    }
  }

  /** The control `part` that says `text` and asks for `event`. */
  #control(
    part: string,
    text: string,
    event: () => Event,
    variant: "primary" | "text" = "primary",
  ) {
    return html`<button
      part=${part}
      class="provatia-button"
      data-variant=${variant}
      aria-disabled=${this.busy ? "true" : nothing}
      @click=${() => {
        this.#ask(event());
      }}
    >
      ${text}
    </button>`;
  }

  /** What leads on from the item on screen, if anything does. */
  #forward(moves: AvailableMoves) {
    const strings = this.locale.strings.navigation;
    // In a linear part a way on, and the end at its last question, is held
    // back until the question is answered or its least time has passed, and
    // offered once its time is up, which no answer to a save tells: the
    // kernel says it when the candidate asks.
    const isLinear = moves.items.length === 0;
    if (isLinear ? !moves.next_ends_test : moves.next) {
      return this.#control(
        "next",
        strings.next,
        () => new NavigateEvent({ move: "next" }),
      );
    }
    // The end is offered also while the kernel holds it back for a minimum
    // time, which only its refusal states.
    return this.#control(
      "check",
      isLinear ? strings.endTest : strings.check,
      () => new CheckAnswersEvent(),
    );
  }

  protected override render() {
    const { moves } = this;
    if (moves === undefined) {
      return nothing;
    }
    const { language } = this.locale;
    const strings = this.locale.strings.navigation;
    const endsEarly =
      moves.items.length === 0 && !moves.next_ends_test && moves.end_test;
    return html`<nav
      part="navigation"
      lang=${language}
      aria-label=${strings.label}
    >
      <div class="side">
        ${
          moves.previous
            ? html`<button
                class="provatia-button"
                part="previous"
                title=${strings.previous}
                aria-label=${strings.previous}
                aria-disabled=${this.busy ? "true" : nothing}
                @click=${() => {
                  this.#ask(new NavigateEvent({ move: "previous" }));
                }}
              >
                <svg
                  class="provatia-icon"
                  viewBox="0 0 20 20"
                  aria-hidden="true"
                >
                  <path d=${BACK} />
                </svg>
                <span class="word">${strings.previous}</span>
              </button>`
            : nothing
        }
        ${
          endsEarly
            ? this.#control(
                "end-test",
                strings.endTest,
                () => new CheckAnswersEvent(),
                "text",
              )
            : nothing
        }
      </div>
      <slot></slot>
      <div class="side">${this.#forward(moves)}</div>
    </nav>`;
  }
}

customElements.define("provatia-navigation", ProvatiaNavigation);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-navigation": ProvatiaNavigation;
  }
}
