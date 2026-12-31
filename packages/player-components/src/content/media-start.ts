import { BUTTON } from "@provatia/tokens/parts/button";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { css, html, nothing, type PropertyValues } from "lit";

import { LocalizedElement } from "../localized-element.js";
import {
  hasFailed,
  isRefusal,
  keepPlace,
  microphoneAnswered,
  playMedia,
} from "./play-media.js";

/**
 * The control that starts `media`, an audio or a video of content with
 * `autoplay` and without `controls`, wherever it stands still before its end:
 * the browser refused to start media that no person started, the media did not
 * load, or the device took the sound for a call; or it is held, and waits for
 * the candidate at first and after a break. Where the browser refused, words
 * under it say so. It goes as the media plays, its focus to the volume
 * control before it, and nothing starts media that has ended, so that it plays
 * once (`specs/player/rendering` "Recording that plays once", INT-105). Media
 * that left the page, as at a break, goes on once it is back.
 */
class ProvatiaMediaStart extends LocalizedElement {
  static override properties = {
    media: { attribute: false },
    isHeld: { attribute: false },
  };

  static override styles = [
    BUTTON,
    FOCUS,
    css`
      :host {
        display: inline-block;
        font-family: var(--provatia-semantic-font-family-body);
        font-size: var(--provatia-semantic-font-size-body);
        line-height: var(--provatia-semantic-font-line-height-body);
        vertical-align: middle;
      }
      [role="alert"] {
        display: block;
        margin-block-start: var(--provatia-semantic-space-gap-small);
        background: var(--provatia-semantic-color-surface-default);
        color: var(--provatia-semantic-color-status-error);
      }
    `,
  ];

  /** The media the control starts. */
  declare media: HTMLMediaElement | undefined;

  /** Whether the media waits for the candidate, and never starts by itself. */
  declare isHeld: boolean;

  /** The media, once it was to start by itself. */
  #started: HTMLMediaElement | undefined;
  /** Whether the browser refused to start it. */
  #isRefused = false;

  constructor() {
    super();
    this.media = undefined;
    this.isHeld = false;
  }

  override connectedCallback(): void {
    super.connectedCallback();
    if (this.isHeld) {
      // It offers the control again after a break.
      this.requestUpdate();
    } else if (this.#started !== undefined) {
      const start = () => this.#start();
      // After the update of the item now under way, which may ask for this
      // code to renew the media's asset URL.
      setTimeout(() => {
        import("./asset-renewal.js").then(start, start);
      });
    }
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    const { media, isHeld } = this;
    if (
      !changed.has("media") ||
      !media ||
      media.controls ||
      !(media.autoplay || isHeld)
    ) {
      return;
    }
    this.#started = media;
    keepPlace(media);
    media.addEventListener("playing", () => {
      this.#isRefused = false;
      if (this.shadowRoot?.activeElement) {
        // The control leaves, and its focus would be lost with it. Where the
        // volume has no control, as on an iPhone, the focus keeps its place.
        this.shadowRoot.querySelector("span")?.focus();
        (this.previousElementSibling as HTMLElement | null)?.focus();
      }
      this.requestUpdate();
    });
    for (const stop of ["pause", "error"]) {
      media.addEventListener(stop, () => this.requestUpdate());
    }
    if (isHeld) {
      return;
    }
    const answered = microphoneAnswered(this);
    if (answered === undefined) {
      this.#start();
    } else {
      // The browser starts it as soon as it can, maybe before this code came.
      media.autoplay = false;
      media.pause();
      media.currentTime = 0;
      void answered.then(() => this.#start());
    }
  }

  /** Whether the media stands still in the page before its end. */
  get #isWaiting(): boolean {
    const media = this.#started;
    return (
      media !== undefined &&
      this.isConnected &&
      !media.ended &&
      (media.paused || hasFailed(media))
    );
  }

  /** Starts the media where it stands still. */
  #start(): void {
    if (this.#isWaiting) {
      this.#started?.play().catch((error: unknown) => {
        this.#isRefused = isRefusal(error);
        this.requestUpdate();
      });
    }
  }

  protected override render() {
    const { language, strings } = this.locale;
    return html`<span tabindex="-1"
      >${
        this.#isWaiting
          ? html`<button
                class="provatia-button"
                part="start"
                lang=${language}
                @click=${() => {
                  // A play that fails leaves the control, which starts it again.
                  if (this.#started !== undefined) {
                    playMedia(this.#started).catch(() => undefined);
                  }
                }}
              >
                ${strings.media.play}
              </button>
              ${
                this.#isRefused
                  ? html`<span role="alert" lang=${language}
                      ><bdi>${strings.media.refused}</bdi></span
                    >`
                  : nothing
              }`
          : nothing
      }</span
    >`;
  }
}

customElements.define("provatia-media-start", ProvatiaMediaStart);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-media-start": ProvatiaMediaStart;
  }
}
