/**
 * The attributes of a media interaction that the QTI 3 shared vocabulary's
 * section 1.2.11 defines, which choose the controls of its player and
 * limit its pauses, under the names the table of its section 1.2 gives
 * them (INT-064).
 */

/** A control of a media interaction's player, as section 1.2.11.1 names it. */
type MediaControl = "play" | "rewind" | "captions" | "audioDescription";

/** The player a media interaction's attributes of section 1.2.11 ask for. */
export interface MediaPlayerVocabulary {
  /** The controls the player offers; none for `none`. */
  readonly controls: ReadonlySet<MediaControl>;
  /**
   * The seconds between the candidate's press of the play control and the
   * start or the resumption of playback, `pause-delay`, 0 where it is not
   * declared.
   */
  readonly pauseDelay: number;
  /**
   * The seconds a pause the candidate makes lasts before playback resumes,
   * `pause-duration`, or `undefined` where a pause lasts until the
   * candidate plays the media again.
   */
  readonly pauseDuration: number | undefined;
  /**
   * The pauses the candidate may make in one play, `pause-count`, or
   * `undefined` for no limit.
   */
  readonly pauseCount: number | undefined;
}

/**
 * The controls of `default`, and of an interaction that names none: those
 * the media interaction offers without the attribute.
 */
const DEFAULT_CONTROLS: readonly MediaControl[] = [
  "play",
  "captions",
  "audioDescription",
];

/** The tokens of `data-qti-media-player-controls` that name one control. */
const CONTROLS: ReadonlyMap<string, MediaControl> = new Map(
  ("play rewind captions audioDescription".split(" ") as MediaControl[]).map(
    (control) => [control, control],
  ),
);

/**
 * The number of seconds, or of pauses, the attribute `name` of
 * `interaction` declares, if it is a number of at least `least`.
 */
function numberOf(
  interaction: Element,
  name: string,
  least: number,
): number | undefined {
  const declared = interaction.getAttribute(name)?.trim() ?? "";
  // `Number` reads empty text as 0.
  const value = declared === "" ? Number.NaN : Number(declared);
  return Number.isFinite(value) && value >= least ? value : undefined;
}

/**
 * The player the media interaction `interaction` asks for. Its
 * `data-qti-media-player-controls` lists controls separated by white space:
 * `none` offers none, whatever stands beside it, `default` stands for the
 * controls the player offers without the attribute, and a token section
 * 1.2.11.1 does not list names nothing. `data-qti-media-player-pause-count` is
 * a whole number above 0, as section 1.2.11.4 states, and the delay and the
 * duration are numbers of seconds of at least 0; a value outside those declares
 * nothing.
 */
export function mediaPlayerVocabulary(
  interaction: Element,
): MediaPlayerVocabulary {
  const tokens = (
    interaction.getAttribute("data-qti-media-player-controls") ?? "default"
  )
    .trim()
    .split(/\s+/);
  const controls = new Set(
    tokens.flatMap((token) => {
      const control = CONTROLS.get(token);
      return token === "default"
        ? DEFAULT_CONTROLS
        : control === undefined
          ? []
          : [control];
    }),
  );
  const pauseCount = numberOf(
    interaction,
    "data-qti-media-player-pause-count",
    1,
  );
  return {
    controls: tokens.includes("none") ? new Set() : controls,
    pauseDelay:
      numberOf(interaction, "data-qti-media-player-pause-delay", 0) ?? 0,
    pauseDuration: numberOf(
      interaction,
      "data-qti-media-player-pause-duration",
      0,
    ),
    pauseCount:
      pauseCount === undefined || !Number.isInteger(pauseCount)
        ? undefined
        : pauseCount,
  };
}

/**
 * Whether the candidate may pause a play in which they have paused
 * `pauses` times already, under `vocabulary`.
 */
export function mayPause(
  vocabulary: MediaPlayerVocabulary,
  pauses: number,
): boolean {
  return vocabulary.pauseCount === undefined || pauses < vocabulary.pauseCount;
}
