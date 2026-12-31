/**
 * The loudest sample of a microphone that hears somebody, at the least, where
 * 1 is the loudest there is: 0.001 is -60 dB. Chosen: in each of ten
 * recordings of a phone whose microphone heard nothing, the loudest was at -75
 * to -76 dB, and a voice whose loudest is at -60 dB is hardly heard by whoever
 * marks it.
 */
const HEARD = 0.001;

/** The most samples that the browser tells of at once: 0.7 seconds at 48 kHz. */
const SAMPLES = 32_768;

/**
 * How much it may miss, in seconds, as while the browser begins to measure.
 * Whoever speaks is heard after that too.
 */
const MISSED_SECONDS = 1;

/**
 * Has the context play nothing, so that its clock waits for no sound output,
 * in a browser that knows the option, as Chromium does. TypeScript's DOM does
 * not know it.
 */
const PLAYS_NOTHING: AudioContextOptions & { sinkId: { type: "none" } } = {
  sinkId: { type: "none" },
};

/**
 * How loud what the microphone gives is, of which nothing is kept or sent. It
 * claims nothing of what it did not hear to the last sample, as where the
 * browser holds the measuring back until a press, or slows down a page out of
 * sight: a microphone is called silent only where it is known to be.
 */
export class Loudness {
  readonly #context: AudioContext;
  readonly #analyser: AnalyserNode;
  readonly #samples = new Float32Array(SAMPLES);
  /** The time of the context up to which it has listened, once it has. */
  #listenedTo: number | undefined;
  /** Whether it has missed no more than {@link MISSED_SECONDS} allows. */
  #isWhole = true;
  /** Since when it has missed no more than that, in seconds by either clock. */
  #wholeSince = { page: 0, context: 0 };
  #loudest = 0;

  private constructor(stream: MediaStream) {
    this.#context = new AudioContext(PLAYS_NOTHING);
    this.#analyser = this.#context.createAnalyser();
    this.#analyser.fftSize = SAMPLES;
    this.#context.createMediaStreamSource(stream).connect(this.#analyser);
  }

  /** The loudness of `stream`, or `undefined` where the browser has none. */
  static of(stream: MediaStream): Loudness | undefined {
    try {
      return new Loudness(stream);
    } catch {
      return undefined;
    }
  }

  /** Forgets what it heard, as a recording begins. */
  begin(): void {
    const { currentTime, state } = this.#context;
    this.#listenedTo = state === "running" ? currentTime : undefined;
    this.#isWhole = true;
    this.#wholeSince = this.#now;
    this.#loudest = 0;
  }

  /** Hears what came since the last time, which is to be soon after it. */
  listen(): void {
    const { currentTime, sampleRate, state } = this.#context;
    if (
      this.#missedSeconds > MISSED_SECONDS ||
      currentTime - (this.#listenedTo ?? currentTime) > SAMPLES / sampleRate
    ) {
      this.#isWhole = false;
      this.#wholeSince = this.#now;
    }
    if (state !== "running") {
      this.#isWhole &&= this.#listenedTo === undefined;
      return;
    }
    this.#listenedTo = currentTime;
    this.#analyser.getFloatTimeDomainData(this.#samples);
    for (const sample of this.#samples) {
      this.#loudest = Math.max(this.#loudest, Math.abs(sample));
    }
  }

  /**
   * The seconds that it has heard without a gap, where nothing louder than an
   * empty room has come since the recording began, and 0 otherwise.
   */
  get unheardSeconds(): number {
    return this.#loudest >= HEARD ? 0 : this.#heardSeconds;
  }

  /**
   * Whether nothing at all has come since the recording began, as from a
   * microphone that is switched off: an empty room gives more. Of a recording
   * so short that it missed as much as it heard, it does not know.
   */
  get isEmpty(): boolean {
    return (
      this.#isWhole &&
      this.#loudest === 0 &&
      this.#heardSeconds > this.#missedSeconds
    );
  }

  /** Ends the measuring. */
  close(): void {
    // One that is closed already is left as it is.
    this.#context.close().catch(() => undefined);
  }

  /** The time by the clock of the page and by that of the context. */
  get #now() {
    return {
      page: performance.now() / 1000,
      context: this.#context.currentTime,
    };
  }

  /** The seconds that it has heard since. */
  get #heardSeconds(): number {
    const { context } = this.#wholeSince;
    return (this.#listenedTo ?? context) - context;
  }

  /**
   * The seconds that it has missed since, by which the clock of the context
   * fell behind that of the page: it stands still while the browser opens the
   * sound output, though the context says that it runs.
   */
  get #missedSeconds(): number {
    const { page, context } = this.#now;
    return page - this.#wholeSince.page - (context - this.#wholeSince.context);
  }
}
