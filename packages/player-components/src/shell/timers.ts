import type { RemainingTime } from "@provatia/kernel-client";
import { BUTTON } from "@provatia/tokens/parts/button";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { HIGHLIGHT } from "@provatia/tokens/parts/highlight";
import { css, html, nothing, type PropertyValues } from "lit";

import {
  clock,
  isWithinWarning,
  limitsShown,
  type Place,
  placeName,
} from "./time-left.js";
import { LocalizedElement } from "../localized-element.js";

/**
 * The time left, which a press hides and shows again, as WCAG 2.2 success
 * criterion 2.2.2 asks of what updates itself. It comes back by itself, and
 * is highlighted, once the minutes the delivery warns at are left, and another
 * press hides it again.
 * Where only the whole test has a limit, the time stands alone; that of a part
 * of the test stands beside its title or number, and that of a question beside
 * its number. Assistive technology does not announce the time as it changes;
 * `<provatia-notices>` tells what is left.
 *
 * @example
 * ```ts
 * import { loadLocale } from "@provatia/player-components";
 *
 * const timers = document.createElement("provatia-timers");
 * timers.locale = await loadLocale(["en"]);
 * timers.timers = [
 *   { unit: "test", identifier: "planets", title: "The planets", seconds: 3540, running: true },
 *   { unit: "section", identifier: "S1", title: "Warm-up", seconds: 600, running: true },
 * ];
 * document.body.append(timers);
 * ```
 */
export class ProvatiaTimers extends LocalizedElement {
  static override properties = {
    timers: { attribute: false },
    deliveryEnd: { attribute: false },
    place: { attribute: false },
    warningMinutes: { attribute: false },
  };

  static override styles = [
    FOCUS,
    BUTTON,
    HIGHLIGHT,
    css`
      :host {
        display: block;
        font-family: var(--provatia-semantic-font-family-body);
        font-size: var(--provatia-semantic-font-size-body);
        font-variant-numeric: tabular-nums;
        line-height: var(--provatia-semantic-font-line-height-body);
      }
      .provatia-button {
        flex-wrap: wrap;
        justify-content: flex-end;
        gap: 0 var(--provatia-semantic-space-gap-large);
        text-align: end;
      }
      .unit {
        margin-inline-end: var(--provatia-component-highlight-inset);
        font-weight: var(--provatia-semantic-font-weight-body);
        font-size: var(--provatia-semantic-font-size-small);
        overflow-wrap: anywhere;
      }
    `,
  ];

  /**
   * The seconds left in each active time limit, with the unit it limits,
   * as the attempt controller exposes them.
   */
  declare timers: readonly RemainingTime[];

  /**
   * The seconds until the delivery's end, as `deliveryEndAhead` has them of
   * the attempt controller's snapshot, or `undefined` for none.
   */
  declare deliveryEnd: number | undefined;

  /**
   * What the candidate knows the item on screen by, whose own time stands
   * beside it: the numbers of its questions, or its title where it stands for
   * none.
   */
  declare place: Place | undefined;

  /**
   * The minutes before the end of a time limit from which the time is shown
   * and highlighted, as the kernel states them; none before it does.
   */
  declare warningMinutes: number | undefined;

  /** Whether the candidate has hidden the time. */
  #isHidden = false;
  /** The identifiers of the limits shown that are within the warning minutes. */
  #ending: readonly (string | undefined)[] = [];

  constructor() {
    super();
    this.timers = [];
    this.deliveryEnd = undefined;
    this.place = undefined;
    this.warningMinutes = undefined;
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    if (
      changed.has("timers") ||
      changed.has("deliveryEnd") ||
      changed.has("warningMinutes")
    ) {
      const ending = limitsShown(this.timers, this.deliveryEnd)
        .filter(({ seconds }) => isWithinWarning(seconds, this.warningMinutes))
        .map(({ identifier }) => identifier);
      if (ending.some((identifier) => !this.#ending.includes(identifier))) {
        this.#isHidden = false;
      }
      this.#ending = ending;
    }
  }

  protected override render() {
    const { language, strings: all } = this.locale;
    const { progress, timers: strings } = all;
    const limits = limitsShown(this.timers, this.deliveryEnd, this.place);
    if (limits.length === 0) {
      return nothing;
    }
    const shown = limits.map(({ place, seconds }) => ({
      name:
        place === undefined
          ? limits.length === 1
            ? undefined
            : strings.whole
          : placeName(place, all, progress.question),
      time: clock(seconds, strings.separator),
      isEnding: isWithinWarning(seconds, this.warningMinutes),
    }));
    const action = this.#isHidden ? strings.show : strings.hide;
    return html`<button
      part="time"
      class="provatia-button"
      data-variant="text"
      lang=${language}
      title=${action}
      aria-label=${
        this.#isHidden
          ? action
          : strings.label(
              shown
                .map(({ name, time }) =>
                  name === undefined ? time : `${name} ${time}`,
                )
                .join(" "),
            )
      }
      @click=${() => {
        this.#isHidden = !this.#isHidden;
        this.requestUpdate();
      }}
    >
      ${
        this.#isHidden
          ? action
          : shown.map(
              ({ name, time, isEnding }) =>
                html`<span part="limit"
                  >${
                    name === undefined
                      ? nothing
                      : html`<span class="unit">${name}</span> `
                  }${
                    isEnding
                      ? html`<mark
                          class="provatia-highlight"
                          .textContent=${time}
                        ></mark>`
                      : html`<span .textContent=${time}></span>`
                  }</span
                > `,
            )
      }
    </button>`;
  }
}

customElements.define("provatia-timers", ProvatiaTimers);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-timers": ProvatiaTimers;
  }
}
