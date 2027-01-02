/**
 * The device check of the start page (`specs/platform/candidate-interface`
 * "Device check before Start"): the candidate plays a sample sound and says
 * whether they heard it, and, where the examination asks, records up to 5
 * seconds of their voice and says whether they heard it played back. The
 * recording stays in the page, and is dropped as the page is left
 * ("Recording of the device check").
 */
import type { DeviceCheck } from "@provatia/platform-client";
import { playTone } from "@provatia/player-components/tone";
import "@provatia/player-components/volume-control";
import { BUTTON } from "@provatia/tokens/parts/button";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { NOTICE } from "@provatia/tokens/parts/notice";
import { PAGE } from "@provatia/tokens/parts/page";
import { css, html, LitElement, nothing, type PropertyValues } from "lit";

import type { Strings } from "../../locales/locale.ts";
import type { PlayerLocale } from "../accepted-code/player-pages.ts";
import { SAMPLE_SOUND_SECONDS, sampleSound } from "./sample-sound.ts";

/** A check the start page takes. */
export type TakenCheck = Exclude<DeviceCheck, "none">;

/** The words of the check, with whom the candidate tells of a failure. */
export type CheckWords = Omit<Strings["deviceCheck"], "automatic">;

/** Where the check stands. */
type Phase =
  | "sound"
  | "soundPlaying"
  | "soundPlayed"
  | "voice"
  /** The browser asks the candidate for the microphone. */
  | "asking"
  | "recording"
  | "playingBack"
  | "playedBack"
  | "passed"
  | "failed"
  /** The candidate goes on without the check. */
  | "skipped";

/** In which a screen reader would speak over what is heard or recorded. */
const SOUNDING: ReadonlySet<Phase> = new Set([
  "soundPlaying",
  "recording",
  "playingBack",
]);

/** Why the check failed, as its words name it. */
type Failure = "soundNotHeard" | "voiceNotHeard" | "refused" | "missing";

/** The seconds of voice the check records at most. */
const RECORDING_SECONDS = 5;

/**
 * How long past its own length a sound may take to end, after which the check
 * goes on: a browser without an output for its audio never ends one.
 */
const LATE_MILLISECONDS = 1_000;

/**
 * The check. It shows Start, the element's content, only once the candidate
 * has passed it or chosen to go on without it. Each step it reaches takes
 * the focus with its words, for a screen reader to read them; what happens
 * within a step, such as that the sound or the recording has ended, is said in
 * a status, but nothing while either sounds or is made: a screen reader would
 * speak over it. A tone tells of the recording, and its seconds left stand in a
 * timer, which is not said by itself.
 */
class ProvatiaDeviceCheck extends LitElement {
  static override properties = {
    check: { attribute: false },
    words: { attribute: false },
    playerLocale: { attribute: false },
    phase: { state: true },
  };

  static override styles = [
    PAGE,
    FOCUS,
    BUTTON,
    NOTICE,
    css`
      :host {
        display: grid;
        justify-items: start;
        gap: var(--provatia-semantic-space-gap-large);
        width: 100%;
      }
      section {
        display: grid;
        justify-items: start;
        width: 100%;
        gap: var(--provatia-semantic-space-gap-medium);
      }
      .actions {
        display: flex;
        flex-wrap: wrap;
        gap: var(--provatia-semantic-space-gap-medium);
      }
      .status {
        color: var(--provatia-semantic-color-text-muted);
      }
    `,
  ];

  /** The check to take. */
  declare check: TakenCheck;
  /** Its words, in the language of the page. */
  declare words: CheckWords;
  /** The player's words in the same language, for its control of the volume. */
  declare playerLocale: PlayerLocale;
  declare phase: Phase;

  #failure: Failure = "soundNotHeard";
  /** The seconds of recording left. */
  #left = RECORDING_SECONDS;
  /** Whether the next update gives the step's words the focus. */
  #isNewStep = false;
  /**
   * Plays the sample sound and the recording as the player plays those of a
   * test, so that whoever hears the one hears the other: an iPhone set to
   * silent plays an audio element, and mutes the Web Audio API (WebKit bug
   * 237322). One element plays both, since WebKit lets one that was played
   * at a press play again without another, as a recording that ends does.
   */
  readonly #audio = new Audio();
  /** Ends the sound that plays, where the browser does not. */
  #late: ReturnType<typeof setTimeout> | undefined;
  #stream: MediaStream | undefined;
  #recorder: MediaRecorder | undefined;
  /** What was recorded, and for how many seconds. */
  #recording: { readonly sound: Blob; readonly seconds: number } | undefined;
  #ticks: ReturnType<typeof setInterval> | undefined;

  constructor() {
    super();
    this.phase = "sound";
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.#drop();
  }

  protected override updated(changed: PropertyValues<this>): void {
    super.updated(changed);
    if (this.#isNewStep) {
      this.#isNewStep = false;
      this.renderRoot.querySelector<HTMLElement>("#step")?.focus();
    }
  }

  protected override render() {
    const { words, phase } = this;
    const isDone = phase === "passed" || phase === "skipped";
    return html`<section aria-labelledby="heading">
        <h2 id="heading">${words.heading[this.check]}</h2>
        ${this.#step()}
        ${
          isDone || phase === "failed"
            ? nothing
            : html`<provatia-volume-control
                .media=${this.#audio}
                .locale=${this.playerLocale}
              ></provatia-volume-control>`
        }
        <div class="actions">${this.#actions()}</div>
        ${this.#question()}
        <p
          class="status"
          role="status"
          aria-live=${SOUNDING.has(phase) ? "off" : nothing}
        >
          ${this.#status()}
        </p>
        ${
          phase === "recording"
            ? html`<p class="status" role="timer">
                ${words.secondsLeft(this.#left)}
              </p>`
            : nothing
        }
      </section>
      ${isDone ? html`<slot></slot>` : nothing}`;
  }

  /** The words of the step, which take the focus as it is reached. */
  #step() {
    const { words, phase } = this;
    if (phase === "failed") {
      return html`<p
        id="step"
        class="provatia-notice"
        data-tone="error"
        tabindex="-1"
      >
        ${words[this.#failure]} ${words.tell}
      </p>`;
    }
    const text =
      phase === "passed"
        ? words.passed[this.check]
        : phase === "skipped"
          ? words.skipped
          : phase.startsWith("sound")
            ? words.listen
            : words.speak(RECORDING_SECONDS);
    return html`<p id="step" tabindex="-1">${text}</p>`;
  }

  #actions() {
    const { words, phase } = this;
    const button = (
      label: string,
      onPress: () => void,
      { isPrimary = false, isBusy = false } = {},
    ) =>
      html`<button
        class="provatia-button"
        data-variant=${isPrimary ? "primary" : nothing}
        aria-disabled=${isBusy ? "true" : nothing}
        @click=${() => {
          if (!isBusy) {
            onPress();
          }
        }}
      >
        ${label}
      </button>`;
    switch (phase) {
      case "sound":
      case "soundPlaying":
        return button(words.play, () => this.#playSound(), {
          isPrimary: true,
          isBusy: phase === "soundPlaying",
        });
      case "soundPlayed":
        return button(words.playAgain, () => this.#playSound());
      case "voice":
      case "asking":
        return button(words.record, () => void this.#record(), {
          isPrimary: true,
          isBusy: phase === "asking",
        });
      case "recording":
        return button(words.stop, () => this.#recorder?.stop(), {
          isPrimary: true,
        });
      case "playingBack":
      case "playedBack":
        return button(words.playBackAgain, () => this.#playBack(), {
          isBusy: phase === "playingBack",
        });
      case "failed":
        return [
          button(words.again, () => this.#go("sound"), { isPrimary: true }),
          button(words.goOn, () => this.#go("skipped")),
        ];
      case "passed":
      case "skipped":
        return nothing;
    }
  }

  /** The question whether the candidate heard what was played, once it was. */
  #question() {
    const { words, phase } = this;
    if (phase !== "soundPlayed" && phase !== "playedBack") {
      return nothing;
    }
    const isSound = phase === "soundPlayed";
    return html`<p id="question">
        ${isSound ? words.soundQuestion : words.voiceQuestion}
      </p>
      <div class="actions" role="group" aria-labelledby="question">
        <button
          class="provatia-button"
          data-variant="primary"
          @click=${() => {
            this.#go(
              isSound && this.check === "sound_and_microphone"
                ? "voice"
                : "passed",
            );
          }}
        >
          ${words.heard}
        </button>
        <button
          class="provatia-button"
          @click=${() => {
            this.#fail(isSound ? "soundNotHeard" : "voiceNotHeard");
          }}
        >
          ${words.notHeard}
        </button>
      </div>`;
  }

  /** What the status says within the step. */
  #status(): string {
    const { words } = this;
    switch (this.phase) {
      case "soundPlaying":
        return words.soundPlaying;
      case "soundPlayed":
        return words.soundEnded;
      case "asking":
        return words.asking;
      case "recording":
        return words.recording;
      case "playingBack":
        return words.playingBack;
      case "playedBack":
        return words.playedBack;
      default:
        return "";
    }
  }

  /** Goes on to the step `phase`, whose words take the focus. */
  #go(phase: Phase): void {
    this.#isNewStep = true;
    this.phase = phase;
  }

  #fail(failure: Failure): void {
    this.#failure = failure;
    this.#release();
    this.#go("failed");
  }

  /**
   * Plays `sound`, of `seconds`, in `phase`, and then shows `ended`, or that
   * nothing was heard where the browser cannot play it. One it does not start
   * for another reason is asked about as one that never ends.
   */
  #play(
    sound: Blob,
    seconds: number,
    phase: "soundPlaying" | "playingBack",
    ended: "soundPlayed" | "playedBack",
  ): void {
    this.#silence();
    this.phase = phase;
    const end = () => {
      this.#silence();
      this.phase = ended;
    };
    this.#audio.onended = end;
    this.#late = setTimeout(end, seconds * 1000 + LATE_MILLISECONDS);
    this.#audio.src = URL.createObjectURL(sound);
    this.#audio.play().catch((error: unknown) => {
      if (error instanceof DOMException && error.name === "NotSupportedError") {
        this.#silence();
        this.#fail(ended === "soundPlayed" ? "soundNotHeard" : "voiceNotHeard");
      }
    });
  }

  #playSound(): void {
    this.#play(
      sampleSound(),
      SAMPLE_SOUND_SECONDS,
      "soundPlaying",
      "soundPlayed",
    );
  }

  /** Stops what plays, and lets go of it. */
  #silence(): void {
    clearTimeout(this.#late);
    this.#audio.onended = null;
    this.#audio.pause();
    URL.revokeObjectURL(this.#audio.src);
  }

  /**
   * Asks the browser for the microphone, and records from it after a tone, for
   * `RECORDING_SECONDS`, or until Stop, then plays the recording back.
   */
  async #record(): Promise<void> {
    this.phase = "asking";
    try {
      this.#stream = await navigator.mediaDevices.getUserMedia({ audio: true });
    } catch (error) {
      this.#fail(
        error instanceof DOMException && error.name === "NotFoundError"
          ? "missing"
          : "refused",
      );
      return;
    }
    await playTone();
    if (!this.isConnected) {
      this.#drop();
      return;
    }
    const recorder = new MediaRecorder(this.#stream);
    const parts: Blob[] = [];
    const beganAt = performance.now();
    recorder.addEventListener("dataavailable", (event) => {
      parts.push(event.data);
    });
    recorder.addEventListener("stop", () => {
      clearInterval(this.#ticks);
      this.#release();
      if (this.isConnected && this.phase === "recording") {
        this.#recording = {
          sound: new Blob(parts, { type: recorder.mimeType }),
          seconds: (performance.now() - beganAt) / 1000,
        };
        this.#playBack();
      }
    });
    try {
      recorder.start();
    } catch {
      // As with a microphone just gone.
      this.#fail("voiceNotHeard");
      return;
    }
    this.#recorder = recorder;
    const endsAt = beganAt + RECORDING_SECONDS * 1000;
    this.#left = RECORDING_SECONDS;
    this.phase = "recording";
    this.#ticks = setInterval(() => {
      const left = Math.max(0, Math.ceil((endsAt - performance.now()) / 1000));
      if (left === 0) {
        recorder.stop();
      } else if (left !== this.#left) {
        this.#left = left;
        this.requestUpdate();
      }
    }, 250);
  }

  #playBack(): void {
    if (this.#recording !== undefined) {
      const { sound, seconds } = this.#recording;
      this.#play(sound, seconds, "playingBack", "playedBack");
    }
  }

  /** Stops the recording and frees the microphone. */
  #release(): void {
    clearInterval(this.#ticks);
    this.#ticks = undefined;
    if (this.#recorder?.state === "recording") {
      this.#recorder.stop();
    }
    this.#recorder = undefined;
    for (const track of this.#stream?.getTracks() ?? []) {
      track.stop();
    }
    this.#stream = undefined;
  }

  /** Frees the microphone and the sound, and drops the recording. */
  #drop(): void {
    this.#release();
    this.#silence();
    this.#recording = undefined;
  }
}

customElements.define("provatia-device-check", ProvatiaDeviceCheck);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-device-check": ProvatiaDeviceCheck;
  }
}
