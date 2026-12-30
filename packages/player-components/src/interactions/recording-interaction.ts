/**
 * The recording interaction, which records a spoken answer: the portable
 * custom interaction of the type identifier `RECORDING_INTERACTION`, which
 * the player runs with this component of its own in place of any module the
 * content names for it (`specs/player/rendering` "Microphone for the
 * recording interaction alone").
 */
import { fileValue } from "@provatia/attempt-controller";
import type { ItemView } from "@provatia/kernel-client";
import { NOTICE } from "@provatia/tokens/parts/notice";
import { ignorePresses, ignoreSecondPress } from "@provatia/tokens/presses";
import { css, html, nothing, type PropertyValues } from "lit";

import { childText, numberOf } from "../accessibility/pnp-document.js";
import { valuesOf } from "../content/response-values.js";
import { ResponseDelayedEvent, ResponseKeptEvent } from "../events.js";
import { LoadedWords } from "../locales/loaded-words.js";
import type { RecordingStrings } from "../locales/locale.js";
import { booleanAttribute } from "./boolean-attribute.js";
import { heldBytes } from "./held-file.js";
import {
  INTERACTION_STYLES,
  InteractionElement,
} from "./interaction-element.js";
import type {
  ItemStatus,
  PortableCustomInteractionComponent,
} from "./renderer.js";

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
  /** The recorder did not start, or handed nothing over. */
  | "empty"
  /** The time left holds no recording, or the item takes no answer. */
  | "unrecorded"
  | "recorded";

/** A recording under way. */
interface Recording {
  readonly recorder: MediaRecorder;
  /** What the recorder has handed over, in order. */
  readonly parts: Blob[];
  /** Settles once the recorder has stopped, and handed over the last part. */
  readonly stopped: Promise<unknown>;
}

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
 * The bits a second of a recording, and those that the upload of
 * `specs/player/performance` "Reference device" sends: 45 seconds of an answer
 * go in 2.
 */
const AUDIO_BITS_PER_SECOND = 32_000;
const UPLOAD_BITS_PER_SECOND = 750_000;

/**
 * The seconds between the end of a recording and a time limit, besides those
 * in which that upload sends it: the recorder stops, the device holds the
 * recording, and the kernel is reached and stores it, which takes a desktop 1
 * on that line, and a slower device longer.
 */
const GIVING_SECONDS = 3;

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
 * heard, or have stood still for `MAX_STILL_SECONDS`, it counts down the
 * seconds of its `data-preparation-seconds`, then records for those of its
 * `data-response-seconds`, each multiplied by the time multiplier of the
 * candidate's PNP document, and reports the recording as its response, a
 * file, with the state `recorded`. Before a time limit it ends as early as
 * the kernel needs to have the recording in time, and it begins none that
 * could not take a second. It records once: a response that holds a
 * file is shown as recorded. While it records, its state is `recording`, so
 * that it says, where the page was reloaded before the recording was saved,
 * that the recording was lost, and starts again.
 *
 * Where its `data-begin-early` is true, the candidate may end the preparation,
 * and record at once. Where its `data-playback` is true, they may end the
 * recording, and hear it once it is recorded, as often as they like: its bytes
 * are those just recorded, or those a `RetrieveFileEvent` asks the host for.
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
 * as the test ends, it stops and reports what it recorded. Where that is
 * nothing, it starts again from the preparation's start: once it is back
 * where it was left, and once the candidate asks where it was completed.
 */
class ProvatiaRecordingInteraction
  extends InteractionElement
  implements PortableCustomInteractionComponent
{
  static override properties = {
    ...InteractionElement.properties,
    portable: { attribute: false },
    secondsLeft: { attribute: false },
    state: { attribute: false },
    status: { attribute: false },
  };

  static override styles = [
    INTERACTION_STYLES,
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
        flex-wrap: wrap;
        column-gap: var(--provatia-semantic-space-gap-small);
        align-items: baseline;
      }
      .left span:last-child {
        font-size: var(--provatia-semantic-font-size-heading);
        font-weight: var(--provatia-semantic-font-weight-heading);
        font-variant-numeric: tabular-nums;
      }
      .playback {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: var(--provatia-semantic-space-gap-medium);
      }
    `,
  ];

  declare portable:
    ItemView["portable_custom_interactions"][number] | undefined;

  declare secondsLeft: () => number;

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
  /** Whether an earlier recording was lost, with its page or as it began. */
  #isLost = false;
  /** The seconds of the phase counted down, as it began and as are left. */
  #counted = 0;
  #left = 0;
  /** Looks at the time of the phase, or at the media it waits for. */
  #ticks: ReturnType<typeof setInterval> | undefined;
  #stream: MediaStream | undefined;
  /** The recording under way. */
  #recording: Recording | undefined;
  /** Settles once a recording that has ended is reported, and is gone then. */
  #given: Promise<void> | undefined;
  /** What follows one that holds nothing, as the last to stop it has it. */
  #next: "asking" | "empty" = "asking";
  /**
   * What the browser is being asked for the microphone by, until it answers
   * or the component leaves the page, whose frame then never answers.
   */
  #asking: symbol | undefined;
  /** Plays the recording to the candidate, once it is given its bytes. */
  readonly #audio = new Audio();
  /** The candidate's wish to hear the recording, until it ends. */
  #hearing: symbol | undefined;
  /** Whether the recording could not be played as the candidate asked. */
  #isUnplayed = false;

  constructor() {
    super();
    this.portable = undefined;
    this.secondsLeft = () => Infinity;
    this.state = undefined;
    this.status = "interacting";
    this.#audio.addEventListener("ended", () => this.#silence());
  }

  get isRecording(): boolean {
    return this.#recording !== undefined;
  }

  /** A recording is always a valid answer, or none. */
  reportValidity(): Promise<boolean> {
    return Promise.resolve(true);
  }

  /**
   * Resolves once a recording that has ended is reported: one still under
   * way goes on, as a host asks this before the time ends too.
   */
  async readResponse(): Promise<void> {
    await this.#given;
  }

  /** Stops recording, reports what was recorded, and frees the microphone. */
  async complete(): Promise<void> {
    this.#stop("empty");
    await this.#given;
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
    this.#silence();
    URL.revokeObjectURL(this.#audio.src);
    this.#audio.removeAttribute("src");
  }

  protected override renderContent(): void {
    super.renderContent();
    this.groupHost("group");
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    super.willUpdate(changed);
    if (!this.hasUpdated) {
      if (valuesOf(this.response, "file").length > 0) {
        this.#phase = "recorded";
      }
      this.#isLost = this.state === RECORDING_STATE;
      if (this.#lets("data-playback")) {
        this.context.waitFor(() => import("../content/volume-control.js"));
      }
    }
    this.#follow();
  }

  /** Keeps the focus in the interaction where the control that has it goes. */
  protected override update(changed: PropertyValues<this>): void {
    const focused = this.shadowRoot?.activeElement;
    super.update(changed);
    if (focused?.isConnected === false) {
      this.focusAfterUpdate(".phase");
    }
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
      // An exception of the frame, which is none of this page's classes.
      this.#show(
        (error as DOMException).name === "NotFoundError"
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
      track.addEventListener("ended", () => this.#lose());
    }
    this.#listen(stream);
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

  /**
   * Starts the preparation, for a recording of `stream`, once the media of the
   * item has been heard.
   */
  #listen(stream: MediaStream): void {
    let heardTo = this.#awaited;
    let stoodSince = performance.now();
    if (heardTo === undefined) {
      this.#prepare(stream);
      return;
    }
    this.#show("listening");
    this.#tick(() => {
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
        this.#prepare(stream);
      }
    });
  }

  /**
   * Stops a preparation, or the wait for it, whose microphone is gone, and
   * says so; a recorder whose microphone is gone stops by itself.
   */
  #lose(): void {
    if (this.#phase === "listening" || this.#phase === "preparing") {
      this.#end("missing");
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

  /** Ends the phase under way, frees the microphone, and shows `phase`. */
  #end(phase: Phase): void {
    clearInterval(this.#ticks);
    release(this.#stream);
    this.#stream = undefined;
    this.#show(phase);
  }

  /** Does `look` from now on, every `TICK_MILLISECONDS`, in place of another. */
  #tick(look: () => void): void {
    clearInterval(this.#ticks);
    this.#ticks = setInterval(look, TICK_MILLISECONDS);
  }

  /**
   * Shows `phase`, and counts down the seconds that `left` gives once some
   * have passed, before `next`.
   */
  #countDown(
    phase: Phase,
    left: (passed: number) => number,
    next: () => void,
  ): void {
    const startedAt = performance.now();
    const count = () => {
      const passed = (performance.now() - startedAt) / 1000;
      this.#left = Math.max(0, Math.ceil(left(passed)));
    };
    count();
    this.#counted = this.#left;
    this.#show(phase);
    this.#tick(() => {
      count();
      this.requestUpdate();
      if (this.#left === 0) {
        next();
      }
    });
  }

  /** Counts the preparation down, where there is one, then records `stream`. */
  #prepare(stream: MediaStream): void {
    const seconds = this.#seconds("data-preparation-seconds");
    if (seconds === 0) {
      this.#record(stream);
    } else {
      this.#countDown(
        "preparing",
        (passed) => seconds - passed,
        () => {
          // "Stop recording" takes the place of "Start recording now".
          ignorePresses(this, "recording");
          this.#record(stream);
        },
      );
    }
  }

  /**
   * The seconds for which a recording that has taken `spoken` may go on: until
   * its response time ends, or as long before a time limit as giving it takes.
   */
  #recordable(spoken: number): number {
    const sending = AUDIO_BITS_PER_SECOND / UPLOAD_BITS_PER_SECOND;
    return Math.min(
      this.#seconds("data-response-seconds") - spoken,
      (this.secondsLeft() - GIVING_SECONDS - spoken * sending) / (1 + sending),
    );
  }

  /**
   * Records `stream` for the response time, and reports that it does, or, with
   * less than a second for it, waits until time is granted. Where the
   * recorder does not start, as with a microphone just gone, it says that
   * nothing was recorded.
   */
  #record(stream: MediaStream): void {
    if (this.#recordable(0) < 1) {
      this.#show("unrecorded");
      this.#tick(() => this.#record(stream));
      return;
    }
    const mimeType = RECORDED_TYPES.find((type) =>
      MediaRecorder.isTypeSupported(type),
    );
    const recorder = new MediaRecorder(stream, {
      ...(mimeType === undefined ? {} : { mimeType }),
      audioBitsPerSecond: AUDIO_BITS_PER_SECOND,
    });
    const parts: Blob[] = [];
    recorder.addEventListener("dataavailable", ({ data }) => {
      parts.push(data);
    });
    const stopped = new Promise((resolve) => {
      recorder.addEventListener("stop", resolve, { once: true });
    });
    try {
      recorder.start(SLICE_MILLISECONDS);
    } catch {
      this.#end("empty");
      return;
    }
    const recording = { recorder, parts, stopped };
    this.#recording = recording;
    void stopped.then(() => {
      // It stopped by itself, as its microphone is gone.
      if (this.#recording === recording) {
        this.#stop("empty");
      }
    });
    this.#countDown(
      "recording",
      (spoken) => this.#recordable(spoken),
      () => this.#stop("empty"),
    );
    this.state = RECORDING_STATE;
    this.report({ base: null }, RECORDING_STATE);
    this.dispatchEvent(new ResponseDelayedEvent());
  }

  /**
   * Stops the recording under way, to be reported once its recorder has
   * handed over the last of it, or whatever comes before a recording. Where
   * nothing was recorded, `next` follows: it starts again by itself where the
   * item takes no answer for now, and once the candidate asks where it ended.
   */
  #stop(next: "asking" | "empty" = "asking"): void {
    this.#next = next;
    const recording = this.#recording;
    if (recording !== undefined) {
      const { recorder, stopped } = recording;
      this.#recording = undefined;
      clearInterval(this.#ticks);
      if (recorder.state !== "inactive") {
        recorder.stop();
      }
      this.#given = Promise.race([
        stopped,
        new Promise((resolve) => setTimeout(resolve, STOP_MILLISECONDS)),
      ]).then(() => this.#give(recording));
    } else if (this.#given === undefined && this.#phase !== "recorded") {
      this.#end(next);
    }
  }

  /**
   * Reports what `recording` holds as the response. One that holds nothing,
   * as where it was stopped within its first 0.1 seconds, is no answer: the
   * response stays as it was.
   */
  async #give({ recorder, parts }: Recording): Promise<void> {
    const type = recorder.mimeType;
    const recorded = new Blob(parts, { type });
    const isEmpty = recorded.size === 0;
    if (isEmpty) {
      this.#isLost = true;
      this.dispatchEvent(new ResponseKeptEvent());
    } else {
      const value = await fileValue(recorded, fileName(type));
      this.state = RECORDED_STATE;
      this.report(value, RECORDED_STATE);
    }
    this.#given = undefined;
    this.#end(isEmpty ? this.#next : "recorded");
  }

  /** Whether the attribute `name` of the interaction lets the candidate. */
  #lets(name: "data-begin-early" | "data-playback"): boolean {
    return booleanAttribute(this.interaction, name);
  }

  /** Plays the recording from its start, or says that it cannot. */
  async #hear(): Promise<void> {
    const hearing = Symbol("hearing");
    this.#hearing = hearing;
    this.#isUnplayed = false;
    this.requestUpdate();
    try {
      if (!this.#audio.hasAttribute("src")) {
        const recorded = await heldBytes(this, this.response);
        if (this.#hearing !== hearing) {
          return;
        }
        this.#audio.src = URL.createObjectURL(recorded);
      }
      this.#audio.currentTime = 0;
      await this.#audio.play();
    } catch {
      // Not where the candidate stopped it before it played.
      if (this.#hearing === hearing) {
        this.#isUnplayed = true;
        this.#silence();
      }
    }
  }

  /** Stops playing the recording. */
  #silence(): void {
    this.#hearing = undefined;
    this.#audio.pause();
    this.requestUpdate();
  }

  /** What the status says of `phase`. */
  #said(phase: Phase, strings: RecordingStrings): string {
    switch (phase) {
      case "recorded":
        return this.#isUnplayed ? strings.unplayed : strings.recorded;
      case "preparing":
      case "recording":
        return strings[phase](this.#counted);
      default:
        return strings[phase];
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
    const mayAskAgain =
      phase === "refused" || phase === "missing" || phase === "empty";
    const isError = mayAskAgain || phase === "impossible" || this.#isUnplayed;
    const isCounted = phase === "preparing" || phase === "recording";
    return html`${this.promptTemplate()}
      <iframe
        hidden
        sandbox="allow-same-origin"
        allow="microphone"
        srcdoc=""
      ></iframe>
      <div part="recording" class="recording" lang=${locale.language}>
        ${
          this.#isLost && phase !== "recorded" && phase !== "unrecorded"
            ? html`<p class="notice provatia-notice">
                <bdi>${strings.lost}</bdi>
              </p>`
            : nothing
        }
        <p
          class=${`phase ${isError ? "provatia-notice" : ""}`}
          data-tone=${isError ? "error" : nothing}
          data-phase=${phase}
          role="status"
          tabindex="-1"
        >
          <bdi>${this.#said(phase, strings)}</bdi>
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
          phase === "preparing" && this.#lets("data-begin-early")
            ? html`<button
                class="provatia-button"
                @click=${() => {
                  if (this.#stream !== undefined) {
                    this.#record(this.#stream);
                  }
                  this.focusAfterUpdate(".phase");
                }}
              >
                ${strings.begin}
              </button>`
            : nothing
        }
        ${
          phase === "recording" && this.#lets("data-playback")
            ? html`<button
                class="provatia-button"
                @click=${() => {
                  this.#stop("empty");
                  this.focusAfterUpdate(".phase");
                }}
              >
                ${strings.end}
              </button>`
            : nothing
        }
        ${
          phase === "recorded" && this.#lets("data-playback")
            ? html`<div class="playback">
                <button
                  class="provatia-button"
                  @click=${() => {
                    if (this.#hearing === undefined) {
                      void this.#hear();
                    } else {
                      this.#silence();
                    }
                    // It would undo the first.
                    ignoreSecondPress();
                  }}
                >
                  ${this.#hearing === undefined ? strings.play : strings.stopPlaying}
                </button>
                <provatia-volume-control
                  .media=${this.#audio}
                  .locale=${locale}
                ></provatia-volume-control>
              </div>`
            : nothing
        }
        ${
          mayAskAgain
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
