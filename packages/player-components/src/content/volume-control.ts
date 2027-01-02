import { FOCUS } from "@provatia/tokens/parts/focus";
import { FRAME } from "@provatia/tokens/parts/frame";
import { css, html, LitElement, type PropertyValues } from "lit";

import { LocalizedElement } from "../localized-element.js";
import { ItemMedia } from "./item-media.js";
import { keepVolume, lastVolume } from "./last-volume.js";

/**
 * What the browser may play of media with `autoplay` before a pause that lasts
 * already stops it, in seconds. Chosen.
 */
const UNHEARD_SECONDS = 0.25;

/** The percent a press of an arrow key moves the volume by. */
const STEP_PERCENT = 10;

/**
 * Whether the browser leaves the volume of `media` to the buttons of the
 * device, as an iPhone does, where a control of the page's would move and
 * change nothing. The volume itself does not tell: WebKit gives back the one
 * just set, and restores its own later.
 */
function isVolumeLocked(media: HTMLMediaElement): boolean {
  // A browser that does not know the pseudo-class throws on it in `matches`.
  return (
    CSS.supports("selector(:volume-locked)") && media.matches(":volume-locked")
  );
}

/**
 * The volume of `media`, an audio or a video of an item, or the sound a page
 * plays before the test: a range from 0 to 100% in steps of 10%, which the
 * arrow keys move, named "Volume" and read with its value. The media starts
 * at the volume the candidate set last, at this control or at the browser's
 * own controls of another media. While the media is muted the control is at
 * 0%, and setting it has the media heard. Where the browser lets no page set the
 * volume, the control hides itself. Since it stands beside every media, it tells
 * the {@link ItemMedia} of its question of each.
 */
class ProvatiaVolumeControl extends LocalizedElement {
  static override shadowRootOptions: ShadowRootInit = {
    ...LitElement.shadowRootOptions,
    delegatesFocus: true,
  };

  static override properties = {
    media: { attribute: false },
  };

  static override styles = [
    FOCUS,
    FRAME,
    css`
      :host {
        display: inline-flex;
        flex-wrap: wrap;
        align-items: center;
        gap: var(--provatia-semantic-space-gap-small);
        background: var(--provatia-semantic-color-surface-default);
        color: var(--provatia-semantic-color-text-default);
        font-family: var(--provatia-semantic-font-family-body);
        font-size: var(--provatia-semantic-font-size-body);
        font-variant-numeric: tabular-nums;
        line-height: var(--provatia-semantic-font-line-height-body);
        vertical-align: middle;
      }
      :host([hidden]) {
        display: none;
      }
      input {
        display: block;
        inline-size: calc(3 * var(--provatia-semantic-size-target));
        min-height: var(--provatia-semantic-size-target);
        margin: 0;
        background: transparent;
        accent-color: var(--provatia-semantic-color-action-default);
      }
    `,
  ];

  /** The media whose volume the control sets. */
  declare media: HTMLMediaElement | undefined;
  /**
   * Whether the media starts by itself, or would unless a support had it wait.
   */
  declare startsAlone: boolean | undefined;

  /** The media of the question that the control stands in. */
  #around: ItemMedia | undefined;
  /** The volume at the last press of the range, and whether it was muted. */
  #before = { volume: 1, muted: false };

  /** Keeps a volume set at the media's own controls as the last. */
  readonly #follow: (event: Event) => void;

  constructor() {
    super();
    this.media = undefined;
    this.#follow = (event) => {
      keepVolume((event.target as HTMLMediaElement).volume);
      this.requestUpdate();
    };
  }

  override connectedCallback(): void {
    super.connectedCallback();
    this.#around = ItemMedia.around(this);
    if (this.hasUpdated) {
      this.#join();
    }
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    if (this.media !== undefined) {
      this.#around?.leave(this.media);
    }
  }

  /** Tells the question that the media is in the page. */
  #join(): void {
    const { media } = this;
    if (media === undefined || !this.isConnected) {
      return;
    }
    this.#around?.follow(
      media,
      this.startsAlone === true && media.controls
        ? {
            goOn: () => {
              if (media.currentTime < UNHEARD_SECONDS) {
                // The browser's controls play what it refuses to start.
                media.play().catch(() => undefined);
              }
            },
          }
        : {},
    );
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    if (changed.has("media")) {
      this.#join();
      changed.get("media")?.removeEventListener("volumechange", this.#follow);
      this.hidden = this.media !== undefined && isVolumeLocked(this.media);
      if (this.media !== undefined && !this.hidden) {
        this.media.volume = lastVolume();
        this.media.addEventListener("volumechange", this.#follow);
      }
    }
  }

  /** Sets the volume of the media, which the next media starts at too. */
  #set({ volume, muted }: { volume: number; muted: boolean }): void {
    keepVolume(volume);
    if (this.media !== undefined) {
      this.media.volume = volume;
      this.media.muted = muted;
    }
    this.requestUpdate();
  }

  protected override render() {
    const { language, strings } = this.locale;
    const volume = this.media?.volume ?? lastVolume();
    const percent = this.media?.muted ? 0 : Math.round(volume * 100);
    const shown = new Intl.NumberFormat(language, { style: "percent" }).format(
      percent / 100,
    );
    return html`<label for="volume" lang=${language}
        >${strings.media.volume}</label
      ><span class="provatia-frame"
        ><input
          id="volume"
          part="volume"
          type="range"
          min="0"
          max="100"
          step=${STEP_PERCENT}
          lang=${language}
          .value=${String(percent)}
          aria-valuetext=${shown}
          @input=${(event: Event) => {
            const volume =
              Number((event.target as HTMLInputElement).value) / 100;
            this.#set({ volume, muted: false });
          }}
          @pointerdown=${() => {
            const { volume = lastVolume(), muted = false } = this.media ?? {};
            this.#before = { volume, muted };
          }}
          @pointercancel=${() => {
            // The touch scrolls the page, and has moved the range before.
            this.#set(this.#before);
          }} /></span
      ><span part="value" aria-hidden="true">${shown}</span>`;
  }
}

customElements.define("provatia-volume-control", ProvatiaVolumeControl);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-volume-control": ProvatiaVolumeControl;
  }
}
