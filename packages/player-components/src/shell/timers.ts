import type { RemainingTime } from "@provatia/kernel-client";
import { BUTTON } from "@provatia/tokens/parts/button";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { HIGHLIGHT } from "@provatia/tokens/parts/highlight";
import { css, html, nothing, type PropertyValues } from "lit";

import { clock, isWithinWarning, unitName } from "./time-left.js";
import { LocalizedElement } from "../localized-element.js";

/** A time left that ends something: a part of the test, or all of it. */
interface Limit {
  /** The title of the part, or `undefined` for the whole test. */
  readonly name: string | undefined;
  readonly seconds: number;
}

/**
 * The times left that matter to the candidate. The attempt ends with the
 * test's time or with its delivery, whichever is first, so that the later of
 * the two never comes; and neither does that of a part that lasts longer than
 * what holds it. Those of the parts come first, the innermost before the
 * others, and that of the whole test last.
 */
export function limitsShown(
  timers: readonly RemainingTime[],
  deliveryEnd: number | undefined,
): Limit[] {
  const whole = Math.min(
    deliveryEnd ?? Infinity,
    ...timers.filter(({ unit }) => unit === "test").map((test) => test.seconds),
  );
  const limits: Limit[] =
    whole === Infinity ? [] : [{ name: undefined, seconds: whole }];
  for (const timer of timers) {
    if (
      timer.unit !== "test" &&
      timer.seconds < (limits[0]?.seconds ?? Infinity)
    ) {
      limits.unshift({ name: unitName(timer), seconds: timer.seconds });
    }
  }
  return limits;
}

/**
 * The time left, which a press hides and shows again, as WCAG 2.2 success
 * criterion 2.2.2 asks of what updates itself. It comes back by itself, and
 * is highlighted, once the minutes the delivery warns at are left, and another
 * press hides it again.
 * Where only the whole test has a limit, the time stands alone; that of a part
 * of the test stands beside its title. Assistive technology does not announce
 * the time as it changes; `<provatia-notices>` tells what is left.
 *
 * @example
 * ```ts
 * import { loadLocale } from "@provatia/player-components";
 *
 * const timers = document.createElement("provatia-timers");
 * timers.locale = await loadLocale(["en"]);
 * timers.timers = [
 *   { unit: "test", identifier: "planets", title: "The planets", seconds: 3540 },
 *   { unit: "section", identifier: "S1", title: "Warm-up", seconds: 600 },
 * ];
 * document.body.append(timers);
 * ```
 */
export class ProvatiaTimers extends LocalizedElement {
  static override properties = {
    timers: { attribute: false },
    deliveryEnd: { attribute: false },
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
      }
    `,
  ];

  /**
   * The seconds left in each active time limit, with the unit it limits,
   * as the attempt controller exposes them.
   */
  declare timers: readonly RemainingTime[];

  /**
   * The seconds until the delivery's end, as the attempt controller exposes
   * them, or `undefined` for none.
   */
  declare deliveryEnd: number | undefined;

  /**
   * The minutes before the end of a time limit from which the time is shown
   * and highlighted, as the kernel states them; none before it does.
   */
  declare warningMinutes: number | undefined;

  /** Whether the candidate has hidden the time. */
  #isHidden = false;
  /** How many of the limits shown are within the warning minutes. */
  #ending = 0;

  constructor() {
    super();
    this.timers = [];
    this.deliveryEnd = undefined;
    this.warningMinutes = undefined;
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    if (
      changed.has("timers") ||
      changed.has("deliveryEnd") ||
      changed.has("warningMinutes")
    ) {
      const ending = limitsShown(this.timers, this.deliveryEnd).filter(
        ({ seconds }) => isWithinWarning(seconds, this.warningMinutes),
      ).length;
      if (ending > this.#ending) {
        this.#isHidden = false;
      }
      this.#ending = ending;
    }
  }

  protected override render() {
    const { language } = this.locale;
    const strings = this.locale.strings.timers;
    const limits = limitsShown(this.timers, this.deliveryEnd);
    if (limits.length === 0) {
      return nothing;
    }
    const shown = limits.map(({ name, seconds }) => ({
      name: name ?? (limits.length === 1 ? undefined : strings.whole),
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
                      ? html`<mark class="provatia-highlight">${time}</mark>`
                      : time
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
