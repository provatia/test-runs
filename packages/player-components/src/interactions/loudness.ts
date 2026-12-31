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
 * How long the browser may take to begin measuring, in milliseconds. Whoever
 * speaks is heard after that too.
 */
const STARTING_MILLISECONDS = 1000;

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
  #begunAt = 0;
  /** The time of the context up to which it has listened, once it has. */
  #listenedTo: number | undefined;
  /** Whether it has listened to all that came, once it had started. */
  #isWhole = true;
  /** The time of the context since which it has missed nothing. */
  #wholeSince = 0;
  #loudest = 0;

  private constructor(stream: MediaStream) {
    this.#context = new AudioContext();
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
    this.#begunAt = performance.now();
    this.#listenedTo = state === "running" ? currentTime : undefined;
    this.#isWhole = true;
    this.#wholeSince = currentTime;
    this.#loudest = 0;
  }

  /** Hears what came since the last time, which is to be soon after it. */
  listen(): void {
    const { currentTime, sampleRate, state } = this.#context;
    if (state !== "running") {
      this.#isWhole &&=
        this.#listenedTo === undefined &&
        performance.now() - this.#begunAt < STARTING_MILLISECONDS;
      return;
    }
    if (
      currentTime - (this.#listenedTo ?? currentTime) >
      SAMPLES / sampleRate
    ) {
      this.#isWhole = false;
      this.#wholeSince = currentTime;
    }
    this.#listenedTo = currentTime;
    this.#analyser.getFloatTimeDomainData(this.#samples);
    for (const sample of this.#samples) {
      this.#loudest = Math.max(this.#loudest, Math.abs(sample));
    }
  }

  /**
   * The seconds to now of which it has missed nothing, where nothing louder
   * than an empty room has come since the recording began, and 0 otherwise.
   */
  get unheardSeconds(): number {
    return this.#listenedTo === undefined || this.#loudest >= HEARD
      ? 0
      : this.#listenedTo - this.#wholeSince;
  }

  /**
   * Whether nothing at all has come since the recording began, as from a
   * microphone that is switched off: an empty room gives more.
   */
  get isEmpty(): boolean {
    return (
      this.#isWhole && this.#listenedTo !== undefined && this.#loudest === 0
    );
  }

  /** Ends the measuring. */
  close(): void {
    // One that is closed already is left as it is.
    this.#context.close().catch(() => undefined);
  }
}
