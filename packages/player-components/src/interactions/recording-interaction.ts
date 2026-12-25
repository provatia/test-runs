/**
 * The recording interaction, which records a spoken answer: the portable
 * custom interaction of the type identifier `RECORDING_INTERACTION`, which
 * the player runs with this component of its own in place of any module the
 * content names for it (`specs/player/rendering` "Microphone for the
 * recording interaction alone").
 */
import { fileValue } from "@provatia/attempt-controller";
import type { ItemView } from "@provatia/kernel-client";
import { BUTTON } from "@provatia/tokens/parts/button";
import { NOTICE } from "@provatia/tokens/parts/notice";
import { css, html, nothing, type PropertyValues } from "lit";

import { childText, numberOf } from "../accessibility/pnp-document.js";
import { ResponseDelayedEvent } from "../events.js";
import {
  INTERACTION_STYLES,
  InteractionElement,
} from "./interaction-element.js";
import { LoadedWords } from "../locales/loaded-words.js";
import type { RecordingStrings } from "../locales/locale.js";
import type {
  ItemStatus,
  PortableCustomInteractionComponent,
} from "./renderer.js";
import { valuesOf } from "./values.js";

/** What the recording interaction is doing, or why it cannot. */
type Phase =
  /** It asks the browser for the microphone, and says what for. */
  | "asking"
  /** The page's permissions policy gives it no microphone. */
  | "impossible"
  /** The candidate or the browser refused the microphone. */
  | "refused"
  /** The browser finds no microphone. */
  | "missing"
  /** It waits for the media of its item that starts by itself. */
  | "listening"
  | "preparing"
  | "recording"
  | "recorded";

/**
 * The media types the interaction records in, the first the browser can:
 * AAC in MP4, which every browser `docs/player.md` serves plays, before
 * Opus in WebM, which Safari plays from 17.4 alone.
 */
const RECORDED_TYPES = [
  "audio/mp4;codecs=mp4a.40.2",
  "audio/mp4",
  "audio/webm;codecs=opus",
];

/**
 * The bits a second of a recording: 45 seconds of an answer are 1.4 Mbit,
 * which the 750 kbit/s upload of `specs/player/performance` "Reference
 * device" sends in 2 seconds.
 */
const AUDIO_BITS_PER_SECOND = 32_000;

/** How often the recorder hands over what it has recorded, in milliseconds. */
const SLICE_MILLISECONDS = 1000;

/**
 * How long a recorder may take to say that it has stopped, after which what it
 * has handed over is the recording.
 */
const STOP_MILLISECONDS = 5000;

/** How often a phase looks at its time or at the media, in milliseconds. */
const TICK_MILLISECONDS = 250;

/**
 * The seconds for which the media may stand still before the preparation
 * starts without it: those that WCAG 2.2, success criterion 2.2.1, gives a
 * person to ask for more time.
 */
const MAX_STILL_SECONDS = 20;

/** The state the interaction reports while it records. */
const RECORDING_STATE = "recording";

/** The state the interaction reports once its answer is recorded. */
const RECORDED_STATE = "recorded";

/** The seconds an attribute of the interaction states, or 0. */
function secondsOf(interaction: Element, name: string): number {
  const seconds = Number(interaction.getAttribute(name));
  return Number.isFinite(seconds) && seconds > 0 ? seconds : 0;
}

/** `seconds` as minutes and seconds, as `0:45`. */
function clock(seconds: number): string {
  return `${String(Math.floor(seconds / 60))}:${String(seconds % 60).padStart(2, "0")}`;
}

/** Frees the microphone of `stream`. */
function release(stream: MediaStream | undefined): void {
  for (const track of stream?.getTracks() ?? []) {
    track.stop();
  }
}

/** The name of a recording of the media type `type`. */
function fileName(type: string): string {
  return type.startsWith("audio/webm") ? "recording.webm" : "recording.m4a";
}

/**
 * The recording interaction. Once the browser grants the microphone, and
 * the media interactions of its item that start by themselves have been
 * heard, or have stood still for `MAX_STILL_SECONDS`, it counts down the seconds of its `data-preparation-seconds`, then records
 * for those of its `data-response-seconds`, each multiplied by the time
 * multiplier of the candidate's PNP document, and reports the recording as
 * its response, a file, with the state `recorded`. It records once: a
 * response that holds a file is shown as recorded. While it records, its
 * state is `recording`, so that it says, where the page was reloaded before
 * the recording was saved, that the recording was lost, and starts again.
 *
 * It asks for the microphone through a frame of its own, which holds no
 * content, runs no script, and has the page's origin, since a browser
 * grants a microphone to no frame of an opaque origin, as the frames of the
 * content's interactions have; the frame's `allow` delegates the microphone
 * to it. A page whose permissions policy keeps the microphone from it is
 * told so before anything is asked, and a refused or missing microphone is
 * told with what the candidate can do, and a control that asks again.
 *
 * Each phase is said once, as it starts, through a status, and the time
 * left shows in a timer that a screen reader reads when asked, so that it
 * is not interrupted each second. Left, or completed by the item renderer
 * as a time limit ends, it stops and reports what it recorded; left during
 * the preparation, it starts again from the preparation's start.
 */
class ProvatiaRecordingInteraction
  extends InteractionElement
  implements PortableCustomInteractionComponent
{
  static override properties = {
    ...InteractionElement.properties,
    portable: { attribute: false },
    state: { attribute: false },
    status: { attribute: false },
  };

  static override styles = [
    INTERACTION_STYLES,
    BUTTON,
    NOTICE,
    css`
      :host {
        display: block;
      }
      .recording {
        display: flex;
        flex-direction: column;
        align-items: flex-start;
        gap: var(--provatia-semantic-space-gap-medium);
      }
      .notice,
      .phase {
        margin: 0;
      }
      .phase[data-phase="recording"]::before {
        content: "";
        display: inline-block;
        inline-size: var(--provatia-semantic-size-badge);
        block-size: var(--provatia-semantic-size-badge);
        margin-inline-end: var(--provatia-semantic-space-gap-small);
        border-radius: 50%;
        background: var(--provatia-semantic-color-status-error);
        forced-color-adjust: none;
      }
      .left {
        margin: 0;
        display: flex;
        gap: var(--provatia-semantic-space-gap-small);
        align-items: baseline;
      }
      .left span:last-child {
        font-size: var(--provatia-semantic-font-size-heading);
        font-weight: var(--provatia-semantic-font-weight-heading);
        font-variant-numeric: tabular-nums;
      }
    `,
  ];

  declare portable:
    ItemView["portable_custom_interactions"][number] | undefined;

  declare state: string | undefined;

  declare status: ItemStatus;

  /** Settles at once: the interaction needs no module of the content. */
  readonly constructed = Promise.resolve();

  readonly #words = new LoadedWords(this, "recording", {
    en: async () =>
      (await import("../locales/recording-english.js")).ENGLISH_RECORDING,
    id: async () =>
      (await import("../locales/recording-indonesian.js")).INDONESIAN_RECORDING,
  });
  #phase: Phase = "asking";
  /** Whether a recording was lost with the page before this one. */
  #isLost = false;
  /** The seconds left of the phase counted down. */
  #left = 0;
  /** When the phase counted down ends, in the clock of `performance.now`. */
  #endsAt = 0;
  /** Counts the phase down, and ends it. */
  #ticks: ReturnType<typeof setInterval> | undefined;
  #stream: MediaStream | undefined;
  /** The recorder while it records, and what settles once it has stopped. */
  #recording:
    | { readonly recorder: MediaRecorder; readonly stopped: Promise<unknown> }
    | undefined;
  #chunks: Blob[] = [];
  /** Settles once the recording last stopped is reported. */
  #reported: Promise<void> = Promise.resolve();
  /**
   * What the browser is being asked for the microphone by, until it answers
   * or the component leaves the page, whose frame then never answers.
   */
  #asking: symbol | undefined;

  constructor() {
    super();
    this.portable = undefined;
    this.state = undefined;
    this.status = "interacting";
  }

  get isRecording(): boolean {
    return this.#recording !== undefined;
  }

  /** A recording is always a valid answer, or none. */
  reportValidity(): Promise<boolean> {
    return Promise.resolve(true);
  }

  /**
   * Resolves once the recording last stopped is reported: one still
   * recording goes on, as a host asks this before the time ends too.
   */
  readResponse(): Promise<void> {
    return this.#reported;
  }

  /** Stops recording, reports what was recorded, and frees the microphone. */
  complete(): Promise<void> {
    this.#stop();
    return this.#reported;
  }

  override connectedCallback(): void {
    super.connectedCallback();
    // As after a break, which kept the component and took its frame.
    this.requestUpdate();
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    // The frame it asked through is gone, and never answers.
    this.#asking = undefined;
    this.#stop();
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    if (changed.has("interaction") || changed.has("context")) {
      this.replaceChildren(...this.promptContent());
      this.groupHost("group");
    }
    if (!this.hasUpdated) {
      if (valuesOf(this.response, "file").length > 0) {
        this.#phase = "recorded";
      }
      this.#isLost = this.state === RECORDING_STATE;
    }
    this.#follow();
  }

  /** Settles once the component shows its words, where they load. */
  protected override async getUpdateComplete(): Promise<boolean> {
    await super.getUpdateComplete();
    await this.#words.loading;
    return super.getUpdateComplete();
  }

  /** Whether the item takes an answer from the candidate. */
  get #takesAnswer(): boolean {
    return !this.readOnly && this.status === "interacting";
  }

  /**
   * Has the interaction do what its state calls for: ask for the microphone
   * where it is in the page, takes an answer, has none yet, and can say what
   * it does, and stop where it takes none. Every update calls it, and what
   * changes that state decides nothing itself: a suspension, a break, and the
   * loading of the words come in any order.
   */
  #follow(): void {
    if (this.#phase === "recorded") {
      return;
    }
    if (!this.#takesAnswer) {
      this.#stop();
    } else if (
      this.#phase === "asking" &&
      this.isConnected &&
      this.#words.locale() !== undefined
    ) {
      void this.#ask();
    }
  }

  /** The frame the microphone is delegated to. */
  get #frame(): HTMLIFrameElement | null {
    return this.renderRoot.querySelector("iframe");
  }

  /**
   * Asks the browser for the microphone through the frame, unless the page
   * cannot record, and starts the preparation once it is granted.
   */
  async #ask(): Promise<void> {
    if (this.#asking !== undefined) {
      return;
    }
    const asking = Symbol("asking");
    this.#asking = asking;
    try {
      await this.#askOnce(() => this.#asking === asking);
    } finally {
      if (this.#asking === asking) {
        this.#asking = undefined;
        this.requestUpdate();
      }
    }
  }

  /** What {@link #ask} does, while `isAsking` says that its answer counts. */
  async #askOnce(isAsking: () => boolean): Promise<void> {
    await this.updateComplete;
    const element = this.#frame;
    if (element?.contentDocument?.URL !== "about:srcdoc") {
      await new Promise((loaded) => {
        element?.addEventListener("load", loaded, { once: true });
      });
    }
    if (!isAsking()) {
      return;
    }
    const frame = this.#frame?.contentWindow;
    const policy = (
      this.#frame?.contentDocument as
        | (Document & {
            featurePolicy?: { allowsFeature(feature: string): boolean };
          })
        | null
        | undefined
    )?.featurePolicy;
    if (
      frame?.navigator.mediaDevices === undefined ||
      typeof MediaRecorder === "undefined" ||
      policy?.allowsFeature("microphone") === false
    ) {
      this.#show("impossible");
      return;
    }
    this.#show("asking");
    let stream: MediaStream;
    try {
      stream = await frame.navigator.mediaDevices.getUserMedia({ audio: true });
    } catch (error) {
      if (!isAsking()) {
        return;
      }
      this.#show(
        error instanceof DOMException && error.name === "NotFoundError"
          ? "missing"
          : "refused",
      );
      return;
    }
    if (!isAsking() || !this.#takesAnswer) {
      release(stream);
      return;
    }
    this.#stream = stream;
    for (const track of stream.getTracks()) {
      // Told when the microphone is gone, as one unplugged, and not when the
      // component frees it.
      track.addEventListener("ended", () => {
        this.#lose();
      });
    }
    this.#listen();
  }

  /**
   * Where the media of the item that is still to be heard of itself stands,
   * or `undefined` where none is.
   */
  get #awaited(): string | undefined {
    const root = this.getRootNode() as Document | ShadowRoot;
    const places = Array.from(
      root.querySelectorAll("provatia-media-interaction"),
      // One whose module still loads has not started its media.
      (media) => (media.matches(":defined") ? media.awaitedAt : 0),
    );
    return places.some((place) => place !== undefined)
      ? places.join()
      : undefined;
  }

  /** Starts the preparation once the media of the item has been heard. */
  #listen(): void {
    clearInterval(this.#ticks);
    let heardTo = this.#awaited;
    let stoodSince = performance.now();
    const prepare = () => {
      this.#countDown("preparing", this.#seconds("data-preparation-seconds"));
    };
    if (heardTo === undefined) {
      prepare();
      return;
    }
    this.#show("listening");
    this.#ticks = setInterval(() => {
      const reached = this.#awaited;
      if (reached !== heardTo) {
        heardTo = reached;
        stoodSince = performance.now();
      }
      if (
        reached === undefined ||
        performance.now() - stoodSince >=
          this.#stretched(MAX_STILL_SECONDS) * 1000
      ) {
        prepare();
      }
    }, TICK_MILLISECONDS);
  }

  /**
   * Stops a preparation, or the wait for it, whose microphone is gone, and
   * says so; a recorder whose microphone is gone stops by itself.
   */
  #lose(): void {
    if (this.#phase === "listening" || this.#phase === "preparing") {
      clearInterval(this.#ticks);
      this.#release();
      this.#show("missing");
    }
  }

  /**
   * The seconds of the attribute `name` of the interaction, multiplied by
   * the time multiplier of the candidate's PNP document.
   */
  #seconds(name: string): number {
    return this.#stretched(secondsOf(this.interaction, name));
  }

  /**
   * `seconds` multiplied by the candidate's time multiplier: the
   * `time-multiplier` of the PNP document's `additional-testing-time`, unless
   * its `prohibit-set` names that support, as the kernel reads it
   * (interpretation INT-065 of the conformance suite).
   */
  #stretched(seconds: number): number {
    const { elements, prohibited } = this.supports.document;
    const time = "additional-testing-time";
    const multiplier = prohibited.has(time)
      ? undefined
      : numberOf(childText(elements.get(time), "time-multiplier"));
    return Math.round(seconds * Math.max(multiplier ?? 1, 1));
  }

  /** Shows `phase`, and says it. */
  #show(phase: Phase): void {
    this.#phase = phase;
    this.requestUpdate();
  }

  /** Counts `phase` down for `seconds`, then goes on to what follows it. */
  #countDown(phase: "preparing" | "recording", seconds: number): void {
    clearInterval(this.#ticks);
    this.#left = seconds;
    this.#endsAt = performance.now() + seconds * 1000;
    this.#show(phase);
    if (phase === "recording") {
      this.#record();
    }
    this.#ticks = setInterval(() => {
      this.#left = Math.max(
        0,
        Math.ceil((this.#endsAt - performance.now()) / 1000),
      );
      this.requestUpdate();
      if (this.#left > 0) {
        return;
      }
      if (this.#phase === "preparing") {
        this.#countDown("recording", this.#seconds("data-response-seconds"));
      } else {
        this.#stop();
      }
    }, TICK_MILLISECONDS);
    if (seconds === 0 && phase === "preparing") {
      this.#countDown("recording", this.#seconds("data-response-seconds"));
    }
  }

  /** Starts recording the microphone, and reports that it records. */
  #record(): void {
    const stream = this.#stream;
    if (stream === undefined) {
      return;
    }
    const mimeType = RECORDED_TYPES.find((type) =>
      MediaRecorder.isTypeSupported(type),
    );
    const recorder = new MediaRecorder(stream, {
      ...(mimeType === undefined ? {} : { mimeType }),
      audioBitsPerSecond: AUDIO_BITS_PER_SECOND,
    });
    this.#chunks = [];
    recorder.addEventListener("dataavailable", (event) => {
      this.#chunks.push(event.data);
    });
    const stopped = new Promise((resolve) => {
      recorder.addEventListener("stop", resolve, { once: true });
    });
    recorder.start(SLICE_MILLISECONDS);
    this.#recording = { recorder, stopped };
    void stopped.then(() => {
      // It stopped by itself, as its microphone is gone.
      if (this.#recording?.recorder === recorder) {
        this.#stop();
      }
    });
    this.state = RECORDING_STATE;
    this.report({ base: null }, RECORDING_STATE);
  }

  /**
   * Stops the countdown and the recording, and reports what was recorded;
   * frees the microphone.
   */
  #stop(): void {
    clearInterval(this.#ticks);
    this.#ticks = undefined;
    const recording = this.#recording;
    this.#recording = undefined;
    if (recording !== undefined) {
      const { recorder, stopped } = recording;
      if (recorder.state !== "inactive") {
        recorder.stop();
      }
      // The microphone is freed once the recorder has given its last part.
      this.#reported = Promise.race([
        stopped,
        new Promise((resolve) => setTimeout(resolve, STOP_MILLISECONDS)),
      ]).then(() => {
        this.#release();
        return this.#give(recorder.mimeType);
      });
      this.dispatchEvent(new ResponseDelayedEvent());
      this.#show("recorded");
      return;
    }
    if (this.#phase !== "recorded") {
      // Left before it recorded, it starts again where it takes an answer.
      this.#phase = "asking";
    }
    this.#release();
  }

  /** Reports the recording of the media type `type` as the response. */
  async #give(type: string): Promise<void> {
    const recording = new Blob(this.#chunks, { type });
    this.#chunks = [];
    const value = await fileValue(recording, fileName(type));
    this.state = RECORDED_STATE;
    this.report(value, RECORDED_STATE);
  }

  /** Frees the microphone, which the browser then shows unused. */
  #release(): void {
    release(this.#stream);
    this.#stream = undefined;
  }

  /** What the status says of `phase`. */
  #said(phase: Phase | "unrecorded", strings: RecordingStrings): string {
    switch (phase) {
      case "asking":
        return strings.asking;
      case "impossible":
        return strings.impossible;
      case "refused":
        return strings.refused;
      case "missing":
        return strings.missing;
      case "listening":
        return strings.listening;
      case "preparing":
        return strings.preparing(this.#seconds("data-preparation-seconds"));
      case "recording":
        return strings.recording(this.#seconds("data-response-seconds"));
      case "recorded":
        return strings.recorded;
      case "unrecorded":
        return strings.unrecorded;
    }
  }

  protected override render() {
    const locale = this.#words.locale();
    if (locale === undefined) {
      return nothing;
    }
    const strings = locale.strings.recording;
    const phase =
      this.#phase === "asking" && !this.#takesAnswer
        ? "unrecorded"
        : this.#phase;
    const isRefused = phase === "refused" || phase === "missing";
    const isCounted = phase === "preparing" || phase === "recording";
    return html`${this.promptTemplate()}
      <iframe
        hidden
        sandbox="allow-same-origin"
        allow="microphone"
        srcdoc=""
      ></iframe>
      <div class="recording" lang=${locale.language}>
        ${
          this.#isLost && phase !== "recorded" && phase !== "unrecorded"
            ? html`<p class="notice provatia-notice">${strings.lost}</p>`
            : nothing
        }
        <p
          class=${`phase ${isRefused || phase === "impossible" ? "provatia-notice" : ""}`}
          data-tone=${isRefused || phase === "impossible" ? "error" : nothing}
          data-phase=${phase}
          role="status"
          tabindex="-1"
        >
          ${this.#said(phase, strings)}
        </p>
        ${
          isCounted
            ? html`<p class="left" role="timer">
                <span
                  >${
                    phase === "preparing"
                      ? strings.preparationLeft
                      : strings.recordingLeft
                  }</span
                >
                <span>${clock(this.#left)}</span>
              </p>`
            : nothing
        }
        ${
          isRefused
            ? html`<button
                class="provatia-button"
                @click=${() => {
                  void this.#ask();
                  // The control goes while the browser is asked.
                  this.focusAfterUpdate(".phase");
                }}
              >
                ${strings.askAgain}
              </button>`
            : nothing
        }
      </div>
      ${this.messagesTemplate()}`;
  }
}

customElements.define(
  "provatia-recording-interaction",
  ProvatiaRecordingInteraction,
);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-recording-interaction": ProvatiaRecordingInteraction;
  }
}
