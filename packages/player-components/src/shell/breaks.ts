/**
 * The control that takes a break and the screen of one (`specs/player/shell`
 * "Control for a break", "Screen of a break", and "Last minute of a break").
 * They load with the first attempt whose candidate is granted breaks, as
 * `@provatia/player-components/breaks`.
 */
import type { Snapshot } from "@provatia/attempt-controller";
import { BUTTON } from "@provatia/tokens/parts/button";
import { DIALOG } from "@provatia/tokens/parts/dialog";
import { FLOATING } from "@provatia/tokens/parts/floating";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { NOTICE } from "@provatia/tokens/parts/notice";
import { ignoreSecondPress, moveFocus } from "@provatia/tokens/presses";
import { css, html, LitElement, nothing, type PropertyValues } from "lit";

import { LoadedWords } from "../locales/loaded-words.js";
import type { BreakStrings } from "../locales/locale.js";
import type { ShippedWords } from "../locales/selection.js";
import { PAGE_HEADING_STYLES } from "./page-heading-styles.js";
import { TEXT_STYLES } from "./text-styles.js";
import {
  clock,
  deliveryEndAhead,
  limitsShown,
  MINUTE_SECONDS,
} from "./time-left.js";
import { QUICK_MILLISECONDS } from "./waits.js";
import { WordedElement } from "./worded-element.js";

const BREAK_WORDS: ShippedWords<BreakStrings> = {
  en: async () => (await import("../locales/breaks-english.js")).ENGLISH_BREAKS,
  id: async () =>
    (await import("../locales/breaks-indonesian.js")).INDONESIAN_BREAKS,
};

/**
 * The candidate asks for a break, or, where `isWanted` is false, takes that
 * back: dispatched by `<provatia-break-control>`, it bubbles to the host.
 */
export class TakeBreakEvent extends Event {
  static readonly type = "provatia-take-break";

  /** Whether the candidate wants the break. */
  readonly isWanted: boolean;

  constructor(isWanted: boolean) {
    super(TakeBreakEvent.type, { bubbles: true, composed: true });
    this.isWanted = isWanted;
  }
}

/**
 * The candidate returns from a break, or asks for the question after one
 * that has ended: dispatched by `<provatia-break>`, it bubbles to the host.
 */
export class ReturnFromBreakEvent extends Event {
  static readonly type = "provatia-return-from-break";

  constructor() {
    super(ReturnFromBreakEvent.type, { bubbles: true, composed: true });
  }
}

/** A component whose words are those of breaks. */
abstract class BreakElement extends WordedElement<"breaks"> {
  protected readonly words = new LoadedWords(this, "breaks", BREAK_WORDS);
}

/** What the control for a break reads of a snapshot of the attempt controller. */
export type BreakControlSnapshot = Pick<Snapshot, "breaks" | "state" | "item">;

/**
 * The control that asks for a break with a `TakeBreakEvent`. While the break
 * asked for has not started after a second, as without a connection, it says
 * that the time runs, and takes that back instead; and once the time of breaks
 * is used up, it says so and does nothing. Where a pause of the test came before
 * the break asked for, it says that the break did not start, until the candidate
 * asks again or comes to another question. Where `isRecording` says that the
 * break would end a recording, it opens a dialog that says so and asks. It shows
 * nothing without breaks, and delegates the focus to its button, so that it is
 * one control of a `<provatia-toolbar>`.
 *
 * @example
 * ```ts
 * import { loadLocale } from "@provatia/player-components";
 * import "@provatia/player-components/breaks";
 *
 * const control = document.createElement("provatia-break-control");
 * control.locale = await loadLocale(["en"]);
 * control.snapshot = {
 *   breaks: { state: "none", secondsLeft: 600 },
 *   state: "in_progress",
 *   item: undefined,
 * };
 * document.body.append(control);
 * ```
 */
export class ProvatiaBreakControl extends BreakElement {
  static override shadowRootOptions: ShadowRootInit = {
    ...LitElement.shadowRootOptions,
    delegatesFocus: true,
  };

  static override properties = {
    snapshot: { attribute: false },
    isRecording: { attribute: false },
  };

  static override styles = [
    TEXT_STYLES,
    FOCUS,
    BUTTON,
    FLOATING,
    DIALOG,
    NOTICE,
    css`
      :host {
        display: inline-block;
        font-size: var(--provatia-semantic-font-size-body);
      }
    `,
  ];

  /** The attempt as the attempt controller exposes it. */
  declare snapshot: BreakControlSnapshot | undefined;

  /**
   * Whether the candidate records an answer now, which a break ends: asked as
   * they ask for a break, which they then confirm.
   */
  declare isRecording: () => boolean;

  /** Whether the break asked for has taken long to start. */
  #isSlow = false;
  /** Whether a pause came before the break asked for. */
  #isOvertaken = false;
  /** Waits before the control takes back the break asked for. */
  #slowTimer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    super();
    this.snapshot = undefined;
    this.isRecording = () => false;
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    if (!changed.has("snapshot")) {
      return;
    }
    const { snapshot } = this;
    const before = changed.get("snapshot");
    const isAskedFor = snapshot?.breaks?.state === "asked_for";
    if (snapshot?.item?.item !== before?.item?.item) {
      this.#isOvertaken = false;
    }
    if (isAskedFor !== (before?.breaks?.state === "asked_for")) {
      clearTimeout(this.#slowTimer);
      this.#isSlow = false;
      this.#isOvertaken =
        snapshot?.breaks?.state === "none" && snapshot.state === "suspended";
      if (isAskedFor) {
        this.#slowTimer = setTimeout(() => {
          this.#isSlow = true;
          this.requestUpdate();
        }, QUICK_MILLISECONDS);
      }
    }
  }

  protected override updated(): void {
    if (!this.isRecording()) {
      // Nothing is left to confirm, as once the time to answer has ended.
      this.#close();
    }
  }

  /** The dialog that asks whether a break may end the recording. */
  get #dialog(): HTMLDialogElement | null {
    return this.renderRoot.querySelector("dialog");
  }

  /** Closes the dialog if it is open, which gives the focus back. */
  #close(): void {
    const dialog = this.#dialog;
    if (dialog?.open === true) {
      moveFocus(() => dialog.close());
    }
  }

  /** Tells the host whether the candidate wants the break. */
  #tell(isWanted: boolean): void {
    this.#close();
    this.dispatchEvent(new TakeBreakEvent(isWanted));
    ignoreSecondPress();
  }

  protected override render() {
    const breaks = this.snapshot?.breaks;
    const locale = this.localeShown;
    if (locale === undefined || breaks === undefined) {
      return nothing;
    }
    const { language } = locale;
    const strings = locale.strings.breaks;
    const isUsedUp = breaks.state === "none" && breaks.secondsLeft === 0;
    const isDisabled = isUsedUp || (breaks.state !== "none" && !this.#isSlow);
    return html`<button
        part="break"
        class="provatia-button"
        lang=${language}
        aria-disabled=${isDisabled ? "true" : nothing}
        @click=${() => {
          if (isDisabled) {
            return;
          }
          if (!this.#isSlow && this.isRecording()) {
            moveFocus(() => this.#dialog?.showModal());
          } else {
            this.#tell(!this.#isSlow);
          }
        }}
      >
        ${
          isUsedUp
            ? strings.usedUp
            : this.#isSlow
              ? strings.cancel
              : strings.take
        }
      </button>
      <div role="status" lang=${language}>
        ${
          this.#isSlow
            ? html`<p class="provatia-notice" data-notice="waiting">
                <bdi>${strings.waiting}</bdi>
              </p>`
            : this.#isOvertaken
              ? html`<p class="provatia-notice" data-notice="overtaken">
                  <bdi>${strings.overtaken}</bdi>
                </p>`
              : nothing
        }
      </div>
      <dialog
        class="provatia-floating provatia-dialog"
        lang=${language}
        aria-labelledby="ends-recording"
      >
        <p id="ends-recording"><bdi>${strings.endsRecording}</bdi></p>
        <div class="provatia-dialog-actions">
          <button
            part="keep-recording"
            class="provatia-button"
            @click=${() => this.#close()}
          >
            ${strings.keepRecording}
          </button>
          <button
            part="end-recording"
            class="provatia-button"
            data-variant="primary"
            @click=${() => this.#tell(true)}
          >
            ${strings.endRecording}
          </button>
        </div>
      </dialog>`;
  }
}

/** What the screen of a break reads of a snapshot of the attempt controller. */
export type BreakSnapshot = Pick<
  Snapshot,
  | "breaks"
  | "timers"
  | "untilDeliveryEnd"
  | "deliveryEndComesFirst"
  | "isConnected"
>;

/**
 * What stands in the place of the question while the candidate is on a
 * break, and after a break that ended without them, until they ask for the
 * question: that their time stands still, with the time left of the breaks
 * where they are limited and until the delivery's end where they can come to
 * it; or that the break is over and the time runs, with the time left. Its control
 * dispatches a `ReturnFromBreakEvent`. Its heading takes the focus with
 * `focus()`, and is described by the time left of the breaks and the time until
 * the delivery's end, each of which is so told once. Assistive technology
 * announces that the last minute of the breaks has begun, that the break is
 * over, and that the connection is gone, and no time as it changes.
 *
 * @example
 * ```ts
 * import { loadLocale } from "@provatia/player-components";
 * import "@provatia/player-components/breaks";
 *
 * const screen = document.createElement("provatia-break");
 * screen.locale = await loadLocale(["en"]);
 * screen.snapshot = {
 *   breaks: { state: "running", secondsLeft: 540 },
 *   timers: [],
 *   untilDeliveryEnd: undefined,
 *   deliveryEndComesFirst: false,
 *   isConnected: true,
 * };
 * document.body.append(screen);
 * ```
 */
export class ProvatiaBreak extends BreakElement {
  static override properties = {
    snapshot: { attribute: false },
    busy: { attribute: false },
  };

  static override styles = [
    TEXT_STYLES,
    PAGE_HEADING_STYLES,
    FOCUS,
    BUTTON,
    NOTICE,
    css`
      :host {
        color: var(--provatia-semantic-color-text-default);
        font-size: var(--provatia-semantic-font-size-body);
      }
      .break,
      [role="status"] {
        display: grid;
        justify-items: start;
        gap: var(--provatia-semantic-space-gap-medium);
      }
      .left {
        font-variant-numeric: tabular-nums;
      }
    `,
  ];

  /** The attempt as the attempt controller exposes it. */
  declare snapshot: BreakSnapshot | undefined;

  /** Whether the candidate has asked to return, and the kernel not answered. */
  declare busy: boolean;

  constructor() {
    super();
    this.snapshot = undefined;
    this.busy = false;
  }

  /** Moves the focus to the heading. */
  override focus(options?: FocusOptions): void {
    this.renderRoot.querySelector("h2")?.focus(options);
  }

  protected override render() {
    const { snapshot } = this;
    const locale = this.localeShown;
    if (locale === undefined || snapshot?.breaks === undefined) {
      return nothing;
    }
    const strings = locale.strings.breaks;
    const { state, secondsLeft } = snapshot.breaks;
    const isRunning = state === "running";
    // The kernel ends a break at its limit, whether or not it can be reached.
    const isOver = !isRunning || secondsLeft === 0;
    // The kernel may have a return whose answer the connection lost.
    const isReturning = !isOver && this.busy && !snapshot.isConnected;
    const written = (seconds: number) =>
      clock(seconds, locale.strings.timers.separator);
    const untilEnd = deliveryEndAhead(snapshot);
    const testLeft = limitsShown(snapshot.timers, untilEnd).find(
      ({ place }) => place === undefined,
    )?.seconds;
    const times = (
      isOver
        ? [
            {
              id: "test-left",
              // What a device without the kernel last knew stood still.
              time:
                testLeft === undefined || isRunning
                  ? undefined
                  : strings.testLeft(written(testLeft)),
            },
          ]
        : [
            {
              id: "left",
              time:
                secondsLeft === undefined
                  ? undefined
                  : strings.left(written(secondsLeft)),
            },
            {
              id: "closes",
              time:
                untilEnd === undefined
                  ? undefined
                  : strings.untilEnd(written(untilEnd)),
            },
          ]
    ).filter(({ time }) => time !== undefined);
    return html`<div class="break" lang=${locale.language}>
      <div role="status" aria-atomic="false">
        <h2
          tabindex="-1"
          aria-describedby=${
            isOver || times.length === 0
              ? nothing
              : times.map(({ id }) => id).join(" ")
          }
        >
          <bdi
            >${
              isOver
                ? strings.over
                : isReturning
                  ? strings.returning
                  : strings.running
            }</bdi
          >
        </h2>
        ${
          !isOver && secondsLeft !== undefined && secondsLeft <= MINUTE_SECONDS
            ? html`<p class="provatia-notice" data-notice="last-minute">
                <bdi>${strings.lastMinute}</bdi>
              </p>`
            : nothing
        }
        ${
          isRunning && !snapshot.isConnected
            ? html`<p class="provatia-notice" data-notice="offline">
                <bdi
                  >${
                    isReturning ? strings.returningOffline : strings.offline
                  }</bdi
                >
              </p>`
            : nothing
        }
      </div>
      ${times.map(
        ({ id, time }) =>
          html`<p class="left" id=${id}><bdi .textContent=${time}></bdi></p>`,
      )}
      <button
        part="return"
        class="provatia-button"
        data-variant="primary"
        aria-disabled=${this.busy ? "true" : nothing}
        @click=${() => {
          if (!this.busy) {
            this.dispatchEvent(new ReturnFromBreakEvent());
            ignoreSecondPress();
          }
        }}
      >
        ${strings.return}
      </button>
    </div>`;
  }
}

customElements.define("provatia-break-control", ProvatiaBreakControl);
customElements.define("provatia-break", ProvatiaBreak);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-break-control": ProvatiaBreakControl;
    "provatia-break": ProvatiaBreak;
  }
  interface HTMLElementEventMap {
    "provatia-take-break": TakeBreakEvent;
    "provatia-return-from-break": ReturnFromBreakEvent;
  }
}
