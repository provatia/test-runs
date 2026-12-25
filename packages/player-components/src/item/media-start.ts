import { BUTTON } from "@provatia/tokens/parts/button";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { css, html, nothing, type PropertyValues } from "lit";

import { LocalizedElement } from "../localized-element.js";
import { playMedia } from "../play-media.js";

/**
 * The control that starts `media`, an audio or a video of content with
 * `autoplay` and without `controls`, where it did not start by itself, as
 * where the browser refuses to start media that no person started, or the
 * media did not load: shown until the media plays, as which its focus goes
 * to the volume control before it, and after which nothing starts the media
 * again, so that it plays once (`specs/player/rendering`
 * "Media", INT-105). Media that left the page as it played, as at a break,
 * goes on from there once it is back. Media whose `autoplay` a media
 * interaction took away is not started.
 */
class ProvatiaMediaStart extends LocalizedElement {
  static override properties = {
    media: { attribute: false },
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
    `,
  ];

  /** The media the control starts. */
  declare media: HTMLMediaElement | undefined;

  /** Whether the media did not start by itself, and has not played since. */
  #isWaiting = false;
  /** Whether the media has played since it was last to start by itself. */
  #hasPlayed = false;
  /** Whether the media played as it left the page, which paused it. */
  #isInterrupted = false;

  constructor() {
    super();
    this.media = undefined;
  }

  override connectedCallback(): void {
    super.connectedCallback();
    const { media } = this;
    if (this.#isInterrupted && media !== undefined) {
      this.#isInterrupted = false;
      // Once the update of the item now under way has renewed its asset URL.
      setTimeout(() => {
        this.#start(media);
      });
    }
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    const { media } = this;
    if (!changed.has("media") || media === undefined) {
      return;
    }
    media.addEventListener("playing", () => {
      this.#hasPlayed = true;
      if (this.shadowRoot?.activeElement) {
        // The control leaves, and its focus would be lost with it.
        (this.previousElementSibling as HTMLElement | null)?.focus();
      }
      this.#isWaiting = false;
      this.requestUpdate();
    });
    if (media.autoplay && !media.controls) {
      media.addEventListener("pause", () => {
        this.#isInterrupted = !this.isConnected && !media.ended;
      });
      this.#start(media);
    }
  }

  /** Starts the media, and offers the control where it does not start. */
  #start(media: HTMLMediaElement): void {
    this.#hasPlayed = false;
    media.play().catch(() => {
      if (!this.#hasPlayed) {
        this.#isWaiting = true;
        this.requestUpdate();
      }
    });
  }

  protected override render() {
    const { language, strings } = this.locale;
    return this.#isWaiting
      ? html`<button
          class="provatia-button"
          part="start"
          lang=${language}
          @click=${() => {
            // A play that fails leaves the control, which starts it again.
            if (this.media !== undefined) {
              playMedia(this.media).catch(() => undefined);
            }
          }}
        >
          ${strings.media.play}
        </button>`
      : nothing;
  }
}

customElements.define("provatia-media-start", ProvatiaMediaStart);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-media-start": ProvatiaMediaStart;
  }
}
