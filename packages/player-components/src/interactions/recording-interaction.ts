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

import { holdsRecordings } from "../accessibility/active-supports.js";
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
import { Loudness } from "./loudness.js";
import type {
  ItemStatus,
  PortableCustomInteractionComponent,
} from "./renderer.js";

/** What the recording interaction is doing, or why it cannot. */
type Phase =
  /** It asks the browser for the microphone, and says what for. */
  | "asking"
  /**
   * The page gives it no microphone, the browser records none, or the content
   * gives no time to speak.
   */
  | "impossible"
  /** The candidate or the browser refused the microphone. */
  | "refused"
  /** The browser finds no microphone, or it went before the recording. */
  | "missing"
  /** It waits for the media of its item that starts by itself. */
  | "listening"
  /** As `listening`, where the candidate plays that media. */
  | "playFirst"
  | "preparing"
  | "recording"
  /** The recorder did not start, or nothing came from it or the microphone. */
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

/**
 * How long the status that tells of a lost recording is in the page before it
 * does: a screen reader says what changes in a status, and not what it holds
 * as it comes. Chosen: too short to be noticed.
 */
const STATUS_MILLISECONDS = 100;

/** How often a phase looks at its time or at the media, in milliseconds. */
const TICK_MILLISECONDS = 250;

/**
 * The seconds for which the media may stand still before the preparation
 * starts without it: those that WCAG 2.2, success criterion 2.2.1, gives a
 * person to ask for more time.
 */
const MAX_STILL_SECONDS = 20;

/**
 * The seconds without a voice, since a recording began, after which the
 * candidate is told that nothing is heard. Chosen: most have begun to speak by
 * then, and most of a recording of 45 seconds is still to come.
 */
const UNHEARD_SECONDS = 5;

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
 * that the recording was lost, and starts again. Where nobody is heard as it
 * begins, it says so until somebody is, and one in which not a sound came is
 * none.
 *
 * Where its `data-begin-early` is true, the candidate may end the preparation,
 * and record at once. Where its `data-playback` is true, they may end the
 * recording, and hear it once it is recorded, as often as they like: its bytes
 * are those just recorded, or those a `RetrieveFileEvent` asks the host for.
 *
 * It asks for the microphone as the page itself, whose answer an iPhone keeps
 * for it, so that the candidate is asked once in a test. That the permissions
 * policy of the page keeps the microphone from it is told before anything is
 * asked, and a refused or missing microphone with what the candidate can do,
 * and a control that asks again.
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
      .waiting {
        /* Takes no room, and stays in the page for assistive technology. */
        position: absolute;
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

  /**
   * Settles once the browser has answered for the microphone, or is not to be
   * asked, until when media that would start by itself waits.
   */
  readonly answered: Promise<void>;
  readonly #settle: () => void;

  readonly #words = new LoadedWords(this, "recording", {
    en: async () =>
      (await import("../locales/recording-english.js")).ENGLISH_RECORDING,
    id: async () =>
      (await import("../locales/recording-indonesian.js")).INDONESIAN_RECORDING,
  });
  #phase: Phase = "asking";
  /** Whether an earlier recording was lost with its page, or held nothing. */
  #isLost = false;
  /** Whether the status that tells so has been in the page before. */
  #tellsLoss = false;
  /** The seconds of the phase counted down, as it began and as are left. */
  #counted = 0;
  #left = 0;
  /** Looks at the time of the phase, or at the media it waits for. */
  #ticks: ReturnType<typeof setInterval> | undefined;
  #stream: MediaStream | undefined;
  /** How loud the microphone is, where the browser measures it. */
  #loudness: Loudness | undefined;
  /** Whether nobody has been heard for {@link UNHEARD_SECONDS} of the recording. */
  #isUnheard = false;
  /** The recording under way. */
  #recording: Recording | undefined;
  /** Settles once a recording that has ended is reported, and is gone then. */
  #given: Promise<void> | undefined;
  /** What follows one that holds nothing, as the last to stop it has it. */
  #next: "asking" | "empty" = "asking";
  /**
   * What the browser is being asked for the microphone by, until it answers
   * or the component leaves the page, which asks anew where it is back.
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
    let settle: () => void = () => undefined;
    this.answered = new Promise((resolve) => {
      settle = resolve;
    });
    this.#settle = settle;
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
    // As after a break, which took the component out of the page and kept it.
    this.requestUpdate();
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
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
    if (changed.has("readOnly") && this.readOnly) {
      // As the test is paused.
      this.#silence();
    }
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

  protected override updated(changed: PropertyValues<this>): void {
    super.updated(changed);
    if (this.#phase !== "asking" || !this.#takesAnswer) {
      this.#settle();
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

  /**
   * Asks the browser for the microphone, unless the page cannot record, and
   * starts the preparation once it is granted.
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
    // What the microphone is for is said before the browser asks, and that a
    // recording was lost.
    await this.updateComplete;
    if (this.#isLost && !this.#tellsLoss) {
      await new Promise((resolve) => setTimeout(resolve, STATUS_MILLISECONDS));
      this.#tellsLoss = true;
      this.requestUpdate();
      await this.updateComplete;
    }
    this.#tellsLoss = true;
    if (!isAsking()) {
      return;
    }
    // A page served without TLS has no devices, and Chromium alone tells of
    // its policy.
    const { mediaDevices } = navigator as Partial<Navigator>;
    const { featurePolicy } = document as {
      featurePolicy?: { allowsFeature(feature: string): boolean };
    };
    if (
      mediaDevices === undefined ||
      typeof MediaRecorder === "undefined" ||
      secondsOf(this.interaction, "data-response-seconds") === 0 ||
      featurePolicy?.allowsFeature("microphone") === false
    ) {
      this.#show("impossible");
      return;
    }
    this.#show("asking");
    let stream: MediaStream;
    try {
      stream = await mediaDevices.getUserMedia({ audio: true });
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
    this.#loudness = Loudness.of(stream);
    for (const track of stream.getTracks()) {
      // Told when the microphone is gone, as one unplugged, and not when the
      // component frees it.
      track.addEventListener("ended", () => this.#lose());
    }
    this.#listen(stream);
  }

  /** The media interactions of the item. */
  get #media() {
    return Array.from(
      (this.getRootNode() as Document | ShadowRoot).querySelectorAll(
        "provatia-media-interaction",
      ),
    );
  }

  /**
   * Where the media of the item stands that starts by itself and has not been
   * heard yet, or `undefined` where none is left.
   */
  get #awaited(): string | undefined {
    const places = this.#media.map(
      // One whose module still loads has not started its media.
      (media) => (media.matches(":defined") ? media.awaitedAt : 0),
    );
    return places.some((place) => place !== undefined)
      ? places.join()
      : undefined;
  }

  /**
   * Starts the preparation, for a recording of `stream`, once the media of the
   * item has been heard, or has stood still for {@link MAX_STILL_SECONDS}
   * without waiting for the candidate to play it.
   */
  #listen(stream: MediaStream): void {
    let heardTo = this.#awaited;
    let stoodSince = performance.now();
    if (heardTo === undefined) {
      this.#prepare(stream);
      return;
    }
    this.#show(holdsRecordings(this.supports) ? "playFirst" : "listening");
    this.#tick(() => {
      const reached = this.#awaited;
      const isHeld = this.#media.some(
        (media) => media.isHeld && media.awaitedAt !== undefined,
      );
      if (reached !== heardTo || isHeld) {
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
    if (["listening", "playFirst", "preparing"].includes(this.#phase)) {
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
    this.#loudness?.close();
    this.#loudness = undefined;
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
    const parts: Blob[] = [];
    let recorder: MediaRecorder;
    let stopped: Promise<unknown>;
    try {
      const mimeType = RECORDED_TYPES.find((type) =>
        MediaRecorder.isTypeSupported(type),
      );
      recorder = new MediaRecorder(stream, {
        ...(mimeType === undefined ? {} : { mimeType }),
        audioBitsPerSecond: AUDIO_BITS_PER_SECOND,
      });
      recorder.addEventListener("dataavailable", ({ data }) => {
        parts.push(data);
      });
      stopped = new Promise((resolve) => {
        recorder.addEventListener("stop", resolve, { once: true });
      });
      recorder.start(SLICE_MILLISECONDS);
    } catch {
      this.#end("empty");
      return;
    }
    this.#loudness?.begin();
    this.#isUnheard = false;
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
      (spoken) => {
        this.#loudness?.listen();
        this.#isUnheard =
          (this.#loudness?.unheardSeconds ?? 0) >= UNHEARD_SECONDS;
        return this.#recordable(spoken);
      },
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
      this.#loudness?.listen();
      const isSilent = this.#loudness?.isEmpty === true;
      if (recorder.state !== "inactive") {
        recorder.stop();
      }
      this.#given = Promise.race([
        stopped,
        new Promise((resolve) => setTimeout(resolve, STOP_MILLISECONDS)),
      ]).then(() => this.#give(recording, isSilent));
    } else if (this.#given === undefined && this.#phase !== "recorded") {
      this.#end(next);
    }
  }

  /**
   * Reports what `recording` holds as the response. One that holds nothing,
   * as where it was stopped within its first 0.1 seconds, or where not a sound
   * came, by `isSilent`, or whose bytes the browser does not give, is no
   * answer: the response stays as it was.
   */
  async #give(
    { recorder, parts }: Recording,
    isSilent: boolean,
  ): Promise<void> {
    const type = recorder.mimeType;
    const recorded = new Blob(isSilent ? [] : parts, { type });
    const value =
      recorded.size === 0
        ? undefined
        : await fileValue(recorded, fileName(type)).catch(() => undefined);
    if (value === undefined) {
      this.#isLost = true;
      this.dispatchEvent(new ResponseKeptEvent());
    } else {
      this.state = RECORDED_STATE;
      this.report(value, RECORDED_STATE);
    }
    this.#given = undefined;
    this.#end(value === undefined ? this.#next : "recorded");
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
      case "asking":
      case "listening":
      case "playFirst":
        return strings[
          this.#seconds("data-preparation-seconds") === 0
            ? (`${phase}Unprepared` as const)
            : phase
        ];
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
    const isLossTold =
      this.#isLost &&
      this.#tellsLoss &&
      phase !== "recorded" &&
      phase !== "unrecorded";
    return html`${this.promptTemplate()}
      <div part="recording" class="recording" lang=${locale.language}>
        <div class=${isLossTold ? nothing : "waiting"} role="status">
          ${
            isLossTold
              ? html`<p class="notice provatia-notice">
                  <bdi>${strings.lost}</bdi>
                </p>`
              : nothing
          }
        </div>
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
                <span .textContent=${clock(this.#left)}></span>
              </p>`
            : nothing
        }
        ${
          phase === "recording"
            ? html`<div role="status">
                ${
                  this.#isUnheard
                    ? html`<p class="notice provatia-notice">
                        <bdi>${strings.unheard}</bdi>
                      </p>`
                    : nothing
                }
              </div>`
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
