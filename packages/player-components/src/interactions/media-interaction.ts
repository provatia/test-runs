import { FIELD } from "@provatia/tokens/parts/field";
import { SELECT } from "@provatia/tokens/parts/select";
import { ignoreSecondPress } from "@provatia/tokens/presses";
import { css, html, nothing } from "lit";

import { ItemMedia } from "../content/item-media.js";
import {
  isRefusal,
  keepPlace,
  onUnloaded,
  playMedia,
  recordingsAfter,
} from "../content/play-media.js";
import { responseOf, valuesOf } from "../content/response-values.js";
import { MediaPlayedEvent } from "../events.js";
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
 * The media interaction: an audio or a video the candidate plays, whose plays
 * the response counts. A play counts once the media goes on, and neither while
 * it is still to load nor where the device cannot play it, each of which is
 * told; so a play left unfinished, as when the candidate leaves the item,
 * counts all the same; the component offers no control that seeks, and a play
 * paused goes on from where it stopped, without counting again. Once
 * `max-plays` plays are counted, no control starts another. Each play counted
 * is shown in the response and reported with a `MediaPlayedEvent` rather than a
 * `ResponseChangedEvent`, since the kernel counts the plays itself, and the
 * count the host then gives the response stands. The media starts on its own
 * where `autostart` is true, the interaction offers the candidate a control
 * that pauses it, and the browser allows it; without that control it waits for
 * the candidate to play it, as WCAG 2.2 success criteria 1.4.2 and 2.2.2 ask of
 * audio and of moving content that start automatically, from a control that
 * starts it, whose play is the one `autostart` asked for. When it waits all the
 * same, and when it stands still, {@link ItemMedia} says. Where the browser
 * refuses to start it, the control that plays it does, and the candidate is
 * told so. It plays again on its own after each play where `loop` is true,
 * while plays remain. The `autoplay` and `loop` of the media element itself are
 * not followed. The plays counted are shown beside the controls. Where the item
 * is looked back on, the media has the browser's controls instead, which play it
 * as often as anybody likes, and no play counts.
 *
 * The controls are those `data-qti-media-player-controls` of the QTI 3 shared
 * vocabulary names, as {@link mediaPlayerVocabulary} reads them: a control that
 * plays and pauses the media; one that returns it to its start, which begins
 * another play; a list of a video's caption and subtitle tracks, each named by
 * its label, or else by its language in the locale's, from which the candidate
 * shows one or none; and a toggle that shows a video's descriptions beneath it,
 * in a live region that announces each. A play the candidate starts or resumes
 * begins after the vocabulary's pause delay, a pause the candidate makes ends
 * after its pause duration, and the control pauses a play no more often than
 * its pause count allows. Whatever the controls, the volume of the media stands
 * among them.
 */
class ProvatiaMediaInteraction extends InteractionElement {
  static override styles = [
    INTERACTION_STYLES,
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
      }
      .description {
        margin-block: var(--provatia-semantic-space-gap-small) 0;
      }
    `,
  ];

  /** The media of the question. */
  #around: ItemMedia | undefined;
  /** The media element that plays, once rendered. */
  #media: HTMLMediaElement | undefined;
  /** Lets the media be played from its start, where its plays are limited. */
  #leavePlace: (() => void) | undefined;
  /** Whether a play is counted and has not reached the media's end. */
  #isPlayStarted = false;
  /**
   * The play that began and is not counted yet, and where the media stood, in
   * seconds, as it first told so.
   */
  #begun: { toldAt?: number } | undefined;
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
  /** Why the media did not play as it was to, by the string that says so. */
  #failure: "refused" | "unloaded" | "unplayable" | undefined;
  /** Whether the candidate turned the video's descriptions on. */
  #isDescribing = false;

  override connectedCallback(): void {
    super.connectedCallback();
    this.#around = ItemMedia.around(this);
    this.#follow();
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    if (this.#around?.isMoving !== true) {
      this.#cancelTimer();
    }
  }

  protected override renderContent(): void {
    const source = [...this.interaction.children].find((child) =>
      MEDIA.has(child.localName),
    );
    const media = slotted(
      "div",
      "media",
      (source === undefined ? undefined : this.context.renderElement(source)) ??
        document.createDocumentFragment(),
    );
    this.#media = media.querySelector("audio, video") ?? undefined;
    if (!this.context.isReviewed) {
      this.#prepare(this.#media);
    }
    // The control of the interaction starts it.
    media.querySelector("provatia-media-start")?.remove();
    const volume = media.querySelector("provatia-volume-control");
    volume?.setAttribute("slot", "volume");
    this.replaceChildren(
      ...this.promptContent(),
      media,
      ...(volume === null ? [] : [volume]),
    );
    this.#follow();
  }

  /** Tells the question that the media is in the page, and how it plays. */
  #follow(): void {
    if (this.#media === undefined || this.context.isReviewed) {
      return;
    }
    this.#around?.follow(this.#media, {
      goOn: () => {
        const isUnderWay = this.#isPlayStarted || this.#begun !== undefined;
        const mayBePaused = this.#vocabulary.controls.has("play");
        if (
          isUnderWay
            ? !mayBePaused
            : mayBePaused &&
              this.#plays === 0 &&
              booleanAttribute(this.interaction, "autostart")
        ) {
          void this.#play();
        }
      },
      awaitedAt: () => this.#awaitedAt,
      noteStill: () => this.requestUpdate(),
    });
  }

  /**
   * Where the media stands, in seconds, until the plays have ended that it
   * makes by itself: the one `autostart` asks for, and those `loop` adds up
   * to `max-plays`, where it sets a limit; then `undefined`.
   */
  get #awaitedAt(): number | undefined {
    if (!booleanAttribute(this.interaction, "autostart")) {
      return undefined;
    }
    const ofItself = booleanAttribute(this.interaction, "loop")
      ? Math.max(this.#maxPlays, 1)
      : 1;
    const isAwaited =
      this.#plays < ofItself ||
      (this.#plays === ofItself && this.#isPlayStarted);
    return isAwaited ? this.#media?.currentTime : undefined;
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
    media.textTracks.addEventListener("addtrack", () => this.requestUpdate());
    media.textTracks.addEventListener("removetrack", () => {
      this.requestUpdate();
    });
    media.textTracks.addEventListener("change", () => this.requestUpdate());
    media.addEventListener("play", () => {
      if (!this.#mayResume) {
        media.pause();
      }
      this.requestUpdate();
    });
    media.addEventListener("playing", () => {
      this.#failure = undefined;
      if (!this.#mayResume) {
        // The item closed while the media loaded.
        media.pause();
      } else if (!this.#isPlayStarted && this.#begun === undefined) {
        this.#begun = {};
        this.#pauses = 0;
      }
      this.requestUpdate();
    });
    // A play counts once the candidate hears or sees it: not as it is asked
    // for, which may wait for the network in vain, nor as it begins, since
    // Firefox plays a sound that the device has nothing to hear by, and tells
    // where it stands, before it gives it up.
    media.addEventListener("timeupdate", () => {
      if (this.#begun === undefined || media.paused) {
        return;
      }
      this.#begun.toldAt ??= media.currentTime;
      if (this.#begun.toldAt !== media.currentTime) {
        this.#count(media);
      }
    });
    onUnloaded(media, () => {
      if (!media.paused) {
        this.#tellFailure(media);
      }
    });
    media.addEventListener("pause", () => {
      // Its end pauses it too, before a loop plays it again, and a control
      // that changed in between would be told of over the next play.
      if (!media.ended) {
        this.requestUpdate();
      }
    });
    // Media loaded anew stops without a `pause` event.
    media.addEventListener("emptied", () => {
      this.#begun = undefined;
      this.requestUpdate();
    });
    if (this.#maxPlays > 0) {
      this.#leavePlace = keepPlace(media);
    }
    media.addEventListener("ended", () => {
      this.#leavePlace?.();
      if (this.#begun !== undefined) {
        this.#count(media);
      }
      this.#begun = undefined;
      this.#isPlayStarted = false;
      if (booleanAttribute(this.interaction, "loop")) {
        void this.#play();
      }
      this.requestUpdate();
    });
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
    return (
      this.#around?.isStill !== true && (this.#isPlayStarted || this.#mayPlay)
    );
  }

  /**
   * Counts the play of `media` that began, which the response shows, and
   * reports it; or stops it, where the attempt was suspended meanwhile.
   */
  #count(media: HTMLMediaElement): void {
    if (!this.#mayPlay) {
      media.pause();
      return;
    }
    this.#begun = undefined;
    this.#isPlayStarted = true;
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
   * Plays the media, going on with the play started or starting another that
   * may start. A browser may refuse a play no candidate started, as `autostart`
   * asks, which the candidate is told, and ends one that a pause follows at
   * once; the candidate then starts it with the control.
   */
  async #play(): Promise<void> {
    const media = this.#media;
    if (media === undefined || !this.#mayResume) {
      return;
    }
    try {
      await playMedia(media);
    } catch (error) {
      if (isRefusal(error)) {
        this.#failure = "refused";
        this.requestUpdate();
      } else if (
        error instanceof DOMException &&
        error.name === "NotSupportedError"
      ) {
        this.#tellFailure(media);
      }
    }
  }

  /**
   * Tells why `media` does not play, and takes back the request to play it,
   * which a browser may keep, so that the control offers to play it again.
   * Firefox gives the error of media it cannot decode to a sound that the
   * device has nothing to hear by.
   */
  #tellFailure(media: HTMLMediaElement): void {
    this.#failure =
      media.error?.code === MediaError.MEDIA_ERR_DECODE
        ? "unplayable"
        : "unloaded";
    this.#begun = undefined;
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
    this.#leavePlace?.();
    media.currentTime = 0;
    this.#begun = undefined;
    this.#isPlayStarted = false;
    this.#playAfterDelay();
    // It would begin a play more.
    ignoreSecondPress();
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
      track.oncuechange = isOn ? () => this.requestUpdate() : null;
    }
    this.requestUpdate();
  }

  /**
   * The names of the caption `tracks`: each track's label, or else its
   * language in the locale's, or, for a track whose `srclang` is empty or no
   * well-formed BCP 47 tag, the locale's word for captions with its place.
   */
  #captionNames(tracks: readonly TextTrack[]): string[] {
    const languages = new Intl.DisplayNames([this.locale.language], {
      type: "language",
    });
    return tracks.map(
      (track, index) =>
        track.label ||
        ((isLanguageTag(track.language)
          ? languages.of(track.language)
          : undefined) ??
          `${this.locale.strings.media.captions} ${String(index + 1)}`),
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
    const maxPlays = this.#maxPlays;
    const pauses = controls.has("play");
    // Without a control that pauses it, the candidate starts the play that
    // `autostart` asks for: no other, but that one again where it stopped, as
    // where the device paused it.
    const mayPress = isPlaying
      ? pauses && mayPause(this.#vocabulary, this.#pauses)
      : !this.#isDelaying &&
        (pauses
          ? this.#mayResume
          : this.#mayResume && (this.#isPlayStarted || this.#plays === 0));
    // A screen reader says over the media, or into the answer recorded after
    // it, what has become of the control under the focus.
    const isFocused =
      this.renderRoot.querySelector("[data-play]:focus") !== null;
    const isBeforeAnswer =
      isFocused &&
      this.#media?.ended === true &&
      recordingsAfter(this.#media).length > 0;
    const isToldLater =
      isBeforeAnswer ||
      (isFocused && !pauses && (isPlaying || this.#isDelaying));
    const captions = controls.has("captions")
      ? this.#tracksOf(CAPTION_KINDS)
      : [];
    const descriptions = controls.has("audioDescription")
      ? this.#tracksOf(new Set(["descriptions"]))
      : [];
    const shown = captions.findIndex((track) => track.mode === "showing");
    const captionNames = this.#captionNames(captions);
    const counted = html`<slot name="volume"></slot>
      <span>
        ${strings.plays}
        ${this.#plays}${maxPlays === 0 ? nothing : ` / ${String(maxPlays)}`}
      </span>`;
    if (this.context.isReviewed) {
      return html`${this.promptTemplate()}
        <slot name="media"></slot>
        <div class="controls" lang=${this.locale.language}>${counted}</div>`;
    }
    return html` ${this.promptTemplate()}
      <slot name="media"></slot>
      <div class="controls" lang=${this.locale.language}>
        ${
          pauses || booleanAttribute(this.interaction, "autostart")
            ? html`<button
                class="provatia-button"
                data-play
                aria-disabled=${mayPress || isToldLater ? nothing : "true"}
                aria-describedby=${this.hasPrompt ? "prompt" : nothing}
                @blur=${() => this.requestUpdate()}
                @click=${({ currentTarget }: Event) => {
                  // Safari gives a button that is pressed no focus.
                  (currentTarget as HTMLElement).focus();
                  if (!mayPress) {
                    return;
                  }
                  if (isPlaying) {
                    this.#pause();
                  } else {
                    this.#playAfterDelay();
                  }
                  // It would undo the first.
                  ignoreSecondPress();
                }}
              >
                ${pauses && (isPlaying || isBeforeAnswer) ? strings.pause : strings.play}
              </button>`
            : nothing
        }
        ${
          controls.has("rewind")
            ? html`<button
                class="provatia-button"
                data-rewind
                aria-disabled=${this.#mayPlay ? nothing : "true"}
                @click=${() => this.#rewind()}
              >
                ${strings.rewind}
              </button>`
            : nothing
        }
        ${counted}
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
              <bdi
                >${this.#isDescribing ? this.#descriptionOf(descriptions) : nothing}</bdi
              >
            </p>`
      }
      ${
        this.#failure === undefined
          ? nothing
          : html`<p role="alert" lang=${this.locale.language}>
              <bdi>${strings[this.#failure]}</bdi>
            </p>`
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
