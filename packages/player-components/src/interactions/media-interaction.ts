import { BUTTON } from "@provatia/tokens/parts/button";
import { FIELD } from "@provatia/tokens/parts/field";
import { SELECT } from "@provatia/tokens/parts/select";
import { css, html, nothing, type PropertyValues } from "lit";

import { MediaPlayedEvent } from "../events.js";
import { playMedia } from "../play-media.js";
import { booleanAttribute } from "./boolean-attribute.js";
import {
  INTERACTION_STYLES,
  InteractionElement,
} from "./interaction-element.js";
import {
  mayPause,
  type MediaPlayerVocabulary,
  mediaPlayerVocabulary,
} from "./media-player-vocabulary.js";
import { slotted } from "./slotted.js";
import { responseOf, valuesOf } from "./values.js";

/** The media a media interaction plays, by element name. */
const MEDIA = new Set(["audio", "video", "object"]);

/** The kinds of text track a candidate chooses to show over a video. */
const CAPTION_KINDS = new Set(["captions", "subtitles"]);

/** The milliseconds in a second, the unit of the vocabulary's timings. */
const MILLISECONDS = 1000;

/**
 * Whether `text` is a well-formed BCP 47 language tag, which
 * `Intl.DisplayNames.prototype.of` requires: it throws a `RangeError` for
 * any other text, as ECMA-402's CanonicalizeLocaleList does.
 */
function isLanguageTag(text: string): boolean {
  try {
    return Intl.getCanonicalLocales(text).length === 1;
  } catch {
    // The RangeError is the answer: the text is no tag.
    return false;
  }
}

/**
 * The media interaction: an audio or a video the candidate plays, whose
 * plays the response counts. A play counts once the media plays, and not
 * while it is still to load, of which a failure is told; so a play left
 * unfinished, as when the candidate leaves the item, counts all the same;
 * the component offers no control that seeks, and a play paused goes on
 * from where it stopped, without counting again. Once `max-plays` plays
 * are counted, no control starts another. Each play counted is shown in
 * the response and reported with a `MediaPlayedEvent` rather than a
 * `ResponseChangedEvent`, since the kernel counts the plays itself, and
 * the count the host then gives the response stands. The media starts on
 * its own where `autostart` is true, the interaction offers the candidate
 * a control that pauses it, and the browser allows it; without that
 * control it waits for the candidate to play it, as WCAG 2.2 success
 * criteria 1.4.2 and 2.2.2 ask of audio and of moving content that start
 * automatically, from a control that starts it, whose play is the one
 * `autostart` asked for. Where the browser refuses to start it, the
 * control that plays it does. It plays again on its own after each play where `loop`
 * is true, while plays remain. The `autoplay` and `loop` of the media
 * element itself are not followed. The plays counted are shown beside the
 * controls.
 *
 * The controls are those `data-qti-media-player-controls` of the QTI 3
 * shared vocabulary names, as {@link mediaPlayerVocabulary} reads them: a
 * control that plays and pauses the media; one that returns it to its
 * start, which begins another play; a list of a video's caption and
 * subtitle tracks, each named by its language in the locale's, from which
 * the candidate shows one or none; and a toggle that shows a video's
 * descriptions beneath it, in a live region that announces each. A play
 * the candidate starts or resumes begins after the vocabulary's pause
 * delay, a pause the candidate makes ends after its pause duration, and
 * the control pauses a play no more often than its pause count allows.
 * Whatever the controls, the volume of the media stands among them.
 */
class ProvatiaMediaInteraction extends InteractionElement {
  static override styles = [
    INTERACTION_STYLES,
    BUTTON,
    FIELD,
    SELECT,
    css`
      :host {
        display: block;
      }
      .controls {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: var(--provatia-semantic-space-gap-medium);
        margin-block-start: var(--provatia-semantic-space-gap-small);
      }
      [role="alert"] {
        margin-block: var(--provatia-semantic-space-gap-small) 0;
        color: var(--provatia-semantic-color-status-error);
      }
      .description {
        margin-block: var(--provatia-semantic-space-gap-small) 0;
      }
    `,
  ];

  /** The media element that plays, once rendered. */
  #media: HTMLMediaElement | undefined;
  /** Whether a play is counted and has not reached the media's end. */
  #isPlayStarted = false;
  /** The pauses the candidate made in the play started. */
  #pauses = 0;
  /**
   * The timer of a play that waits for the pause delay, or of a pause that
   * waits for the pause duration to end, which an update of the
   * interaction or the component's removal cancels.
   */
  #timer: ReturnType<typeof setTimeout> | undefined;
  /** Whether the timer is that of a play waiting for the pause delay. */
  #isDelaying = false;
  /** Whether the media did not load as it was to play. */
  #isUnloaded = false;
  /**
   * Whether the media played as the component left the page, which paused it,
   * as at a break, and has not gone on since.
   */
  #isInterrupted = false;
  /** Whether the candidate turned the video's descriptions on. */
  #isDescribing = false;

  /**
   * Where the media stands, in seconds, until the plays have ended that it
   * makes by itself: the one `autostart` asks for, and those `loop` adds up
   * to `max-plays`, where it sets a limit; then `undefined`.
   */
  get awaitedAt(): number | undefined {
    if (!booleanAttribute(this.interaction, "autostart")) {
      return undefined;
    }
    if (!this.hasUpdated) {
      return 0;
    }
    const ofItself = booleanAttribute(this.interaction, "loop")
      ? Math.max(this.#maxPlays, 1)
      : 1;
    const isAwaited =
      this.#plays < ofItself ||
      (this.#plays === ofItself && this.#isPlayStarted);
    return isAwaited ? this.#media?.currentTime : undefined;
  }

  override connectedCallback(): void {
    super.connectedCallback();
    if (this.#isInterrupted && !this.#vocabulary.controls.has("play")) {
      // No control lets the play go on, which waits for the asset URLs that
      // the update of the item now under way may renew.
      this.#timer = setTimeout(() => {
        void this.#play();
      });
    }
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.#cancelTimer();
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    if (changed.has("interaction") || changed.has("context")) {
      const source = [...this.interaction.children].find((child) =>
        MEDIA.has(child.localName),
      );
      const media = slotted(
        "div",
        "media",
        (source === undefined
          ? undefined
          : this.context.renderElement(source)) ??
          document.createDocumentFragment(),
      );
      this.#media = media.querySelector("audio, video") ?? undefined;
      this.#prepare(this.#media);
      const volume = media.querySelector("provatia-volume-control");
      volume?.setAttribute("slot", "volume");
      this.replaceChildren(
        ...this.promptContent(),
        media,
        ...(volume === null ? [] : [volume]),
      );
    }
  }

  /** The player the interaction's shared vocabulary asks for. */
  get #vocabulary(): MediaPlayerVocabulary {
    return mediaPlayerVocabulary(this.interaction);
  }

  /**
   * Takes the browser's controls from `media`, which the component's
   * controls replace, and its own `autoplay` and `loop`, which would start
   * a play no pause control stops and repeat one without the `ended` event
   * that a play is counted by, so that only the interaction's `autostart`
   * and `loop` start plays; and follows its plays.
   */
  #prepare(media: HTMLMediaElement | undefined): void {
    if (media === undefined) {
      return;
    }
    media.controls = false;
    media.autoplay = false;
    media.loop = false;
    media.textTracks.addEventListener("addtrack", () => {
      this.requestUpdate();
    });
    media.textTracks.addEventListener("removetrack", () => {
      this.requestUpdate();
    });
    media.textTracks.addEventListener("change", () => {
      this.requestUpdate();
    });
    media.addEventListener("play", () => {
      if (!this.#mayResume) {
        media.pause();
      }
      this.requestUpdate();
    });
    // A play counts once the candidate hears or sees it, not as it is asked
    // for, which may wait for the network in vain.
    media.addEventListener("playing", () => {
      this.#isUnloaded = false;
      this.#isInterrupted = false;
      if (!this.#mayResume) {
        // The attempt was suspended while the media loaded.
        media.pause();
      } else if (!this.#isPlayStarted) {
        this.#isPlayStarted = true;
        this.#pauses = 0;
        this.#count();
      }
      this.requestUpdate();
    });
    // Media that names its files by `source` fails with the last of them,
    // whose event does not bubble.
    media.addEventListener(
      "error",
      ({ target }) => {
        const sources = media.querySelectorAll("source");
        if (
          !media.paused &&
          (target === media || target === sources[sources.length - 1])
        ) {
          this.#tellUnloaded(media);
        }
      },
      { capture: true },
    );
    media.addEventListener("pause", () => {
      this.#isInterrupted ||= !this.isConnected && !media.ended;
      this.requestUpdate();
    });
    // Media loaded anew stops without a `pause` event.
    media.addEventListener("emptied", () => {
      this.requestUpdate();
    });
    media.addEventListener("ended", () => {
      this.#isPlayStarted = false;
      if (booleanAttribute(this.interaction, "loop")) {
        void this.#play();
      }
      this.requestUpdate();
    });
    if (
      booleanAttribute(this.interaction, "autostart") &&
      this.#vocabulary.controls.has("play")
    ) {
      void this.#play();
    }
  }

  /** The plays counted. */
  get #plays(): number {
    const [plays] = valuesOf(this.response, "integer");
    return typeof plays === "number" ? plays : 0;
  }

  /** The most plays, 0 for no limit. */
  get #maxPlays(): number {
    return Number(this.interaction.getAttribute("max-plays") ?? "0");
  }

  /**
   * Whether a further play may start: the content rendered a media element,
   * one play remains, and the interaction is not read-only, since each play
   * counts in the response.
   */
  get #mayPlay(): boolean {
    return (
      this.#media !== undefined &&
      !this.readOnly &&
      (this.#maxPlays === 0 || this.#plays < this.#maxPlays)
    );
  }

  /** Whether the control may play the media: a play goes on, or may start. */
  get #mayResume(): boolean {
    return this.#isPlayStarted || this.#mayPlay;
  }

  /** Counts a play, which the response shows, and reports it. */
  #count(): void {
    const plays = this.#plays + 1;
    this.response = responseOf([plays], "integer", "single");
    this.noteChange();
    this.dispatchEvent(new MediaPlayedEvent(this.responseIdentifier, plays));
  }

  /** Cancels the timer of a delayed play or of a timed pause, if any. */
  #cancelTimer(): void {
    clearTimeout(this.#timer);
    this.#timer = undefined;
    this.#isDelaying = false;
  }

  /**
   * Plays the media, going on with the play started or starting another
   * that may start. A browser may
   * refuse a play no candidate started, as `autostart` asks, and ends one that
   * a pause follows at once; the candidate then starts it with the control, so
   * both are let go.
   */
  async #play(): Promise<void> {
    const media = this.#media;
    if (media === undefined || !this.#mayResume) {
      return;
    }
    try {
      await playMedia(media);
    } catch (error) {
      if (error instanceof DOMException && error.name === "NotSupportedError") {
        this.#tellUnloaded(media);
      }
    }
  }

  /**
   * Tells that `media` did not load, and takes back the request to play it,
   * which a browser may keep, so that the control offers to play it again.
   */
  #tellUnloaded(media: HTMLMediaElement): void {
    this.#isUnloaded = true;
    media.pause();
    this.requestUpdate();
  }

  /**
   * Plays the media once the pause delay has passed, as when the candidate
   * presses the control that plays it.
   */
  #playAfterDelay(): void {
    this.#cancelTimer();
    const delay = this.#vocabulary.pauseDelay * MILLISECONDS;
    if (delay === 0) {
      void this.#play();
      return;
    }
    this.#isDelaying = true;
    this.#timer = setTimeout(() => {
      this.#cancelTimer();
      void this.#play();
    }, delay);
    this.requestUpdate();
  }

  /**
   * Pauses the media, where the pause count allows another pause, and
   * resumes it once the pause duration has passed, where it has one.
   */
  #pause(): void {
    const media = this.#media;
    const vocabulary = this.#vocabulary;
    if (media === undefined || !mayPause(vocabulary, this.#pauses)) {
      return;
    }
    this.#pauses += 1;
    media.pause();
    if (vocabulary.pauseDuration !== undefined) {
      this.#timer = setTimeout(() => {
        this.#cancelTimer();
        void this.#play();
      }, vocabulary.pauseDuration * MILLISECONDS);
    }
  }

  /**
   * Returns the media to its start, which begins another play where one
   * may start; the play under way ends there.
   */
  #rewind(): void {
    const media = this.#media;
    if (media === undefined || !this.#mayPlay) {
      return;
    }
    this.#cancelTimer();
    media.pause();
    media.currentTime = 0;
    this.#isPlayStarted = false;
    this.#playAfterDelay();
  }

  /** The text tracks of the media of `kinds`, if it is a video. */
  #tracksOf(kinds: ReadonlySet<string>): TextTrack[] {
    return this.#media instanceof HTMLVideoElement
      ? [...this.#media.textTracks].filter((track) => kinds.has(track.kind))
      : [];
  }

  /** Shows the caption track at `index` of `tracks`, and hides the others. */
  #showCaptions(tracks: readonly TextTrack[], index: number): void {
    tracks.forEach((track, at) => {
      track.mode = at === index ? "showing" : "disabled";
    });
    this.requestUpdate();
  }

  /**
   * Turns the video's description tracks on, hidden, so that the browser
   * reports their cues, which the component shows, or off.
   */
  #describe(tracks: readonly TextTrack[], isOn: boolean): void {
    this.#isDescribing = isOn;
    for (const track of tracks) {
      track.mode = isOn ? "hidden" : "disabled";
      track.oncuechange = isOn
        ? () => {
            this.requestUpdate();
          }
        : null;
    }
    this.requestUpdate();
  }

  /**
   * The names of the caption `tracks`: each track's language in the
   * locale's, or, for a track whose `srclang` is empty or no well-formed
   * BCP 47 tag, the locale's word for captions with its place.
   */
  #captionNames(tracks: readonly TextTrack[]): string[] {
    const languages = new Intl.DisplayNames([this.locale.language], {
      type: "language",
    });
    return tracks.map(
      (track, index) =>
        (isLanguageTag(track.language)
          ? languages.of(track.language)
          : undefined) ??
        `${this.locale.strings.media.captions} ${String(index + 1)}`,
    );
  }

  /** The text of the descriptions the video shows at its current time. */
  #descriptionOf(tracks: readonly TextTrack[]): string {
    return tracks
      .flatMap((track) => [...(track.activeCues ?? [])])
      .map((cue) => (cue instanceof VTTCue ? cue.text : ""))
      .join(" ");
  }

  protected override render() {
    const strings = this.locale.strings.media;
    const { controls } = this.#vocabulary;
    const isPlaying = this.#media !== undefined && !this.#media.paused;
    const mayToggle = isPlaying
      ? mayPause(this.#vocabulary, this.#pauses)
      : this.#mayResume && !this.#isDelaying;
    const maxPlays = this.#maxPlays;
    // The play autostart asks for, which the candidate starts where no
    // control that pauses it is offered; once begun, it starts no other.
    const startsOnce =
      booleanAttribute(this.interaction, "autostart") && !controls.has("play");
    // It goes on after a break by the same control, where the browser refuses
    // to have it do so by itself.
    const mayStart =
      !this.#isDelaying &&
      (this.#isInterrupted ||
        (this.#plays === 0 && !this.#isPlayStarted && this.#mayPlay));
    const captions = controls.has("captions")
      ? this.#tracksOf(CAPTION_KINDS)
      : [];
    const descriptions = controls.has("audioDescription")
      ? this.#tracksOf(new Set(["descriptions"]))
      : [];
    const shown = captions.findIndex((track) => track.mode === "showing");
    const captionNames = this.#captionNames(captions);
    return html` ${this.promptTemplate()}
      <slot name="media"></slot>
      <div class="controls" lang=${this.locale.language}>
        ${
          controls.has("play")
            ? html`<button
                class="provatia-button"
                data-play
                aria-disabled=${mayToggle ? nothing : "true"}
                aria-describedby=${this.hasPrompt ? "prompt" : nothing}
                @click=${() => {
                  if (!mayToggle) {
                    return;
                  }
                  if (isPlaying) {
                    this.#pause();
                  } else {
                    this.#playAfterDelay();
                  }
                }}
              >
                ${isPlaying ? strings.pause : strings.play}
              </button>`
            : nothing
        }
        ${
          startsOnce
            ? html`<button
                class="provatia-button"
                data-start
                aria-disabled=${mayStart ? nothing : "true"}
                aria-describedby=${this.hasPrompt ? "prompt" : nothing}
                @click=${() => {
                  if (mayStart) {
                    this.#playAfterDelay();
                  }
                }}
              >
                ${strings.play}
              </button>`
            : nothing
        }
        ${
          controls.has("rewind")
            ? html`<button
                class="provatia-button"
                data-rewind
                aria-disabled=${this.#mayPlay ? nothing : "true"}
                @click=${() => {
                  this.#rewind();
                }}
              >
                ${strings.rewind}
              </button>`
            : nothing
        }
        <slot name="volume"></slot>
        <span>
          ${strings.plays}
          ${this.#plays}${maxPlays === 0 ? nothing : ` / ${String(maxPlays)}`}
        </span>
        ${
          captions.length === 0
            ? nothing
            : html`<label for="captions">${strings.captions}</label>
                <span class="provatia-select"
                  ><select
                    id="captions"
                    part="captions"
                    class="provatia-field-control"
                    @change=${(event: Event) => {
                      this.#showCaptions(
                        captions,
                        Number((event.target as HTMLSelectElement).value),
                      );
                    }}
                  >
                    <option value="-1" .selected=${shown === -1}>
                      ${strings.captionsOff}
                    </option>
                    ${captionNames.map(
                      (name, index) =>
                        html`<option
                          value=${index}
                          .selected=${index === shown}
                        >
                          ${name}
                        </option>`,
                    )}
                  </select></span
                >`
        }
        ${
          descriptions.length === 0
            ? nothing
            : html`<button
                class="provatia-button"
                data-describe
                aria-pressed=${String(this.#isDescribing)}
                @click=${() => {
                  this.#describe(descriptions, !this.#isDescribing);
                }}
              >
                ${strings.audioDescription}
              </button>`
        }
      </div>
      ${
        descriptions.length === 0
          ? nothing
          : html`<p class="description" aria-live="polite">
              ${this.#isDescribing ? this.#descriptionOf(descriptions) : nothing}
            </p>`
      }
      ${
        this.#isUnloaded
          ? html`<p role="alert" lang=${this.locale.language}>
              ${strings.unloaded}
            </p>`
          : nothing
      }
      ${this.messagesTemplate()}`;
  }
}

customElements.define("provatia-media-interaction", ProvatiaMediaInteraction);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-media-interaction": ProvatiaMediaInteraction;
  }
}
