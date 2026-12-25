import { childText, numberOf, positiveOf } from "./pnp-document.js";

/** What speech repeats of the candidate's typing, as `typing-echo` names it. */
type TypingEcho = "characters" | "words" | "characters-and-words" | "none";

/**
 * How the player speaks to the candidate: the settings of their PNP document's
 * `spoken`, each that the document does not give at the default the PNP XSD
 * gives it.
 */
export interface SpokenSettings {
  /** The rate of speech in words per minute, 180 by default. */
  readonly speechRate: number;
  /** The pitch of speech, from 0 for low to 1 for high, 0.5 by default. */
  readonly pitch: number;
  /**
   * The volume of speech, from 0, silence, to 1, full volume, and 0.5 by
   * default; the XSD's VolumeDType bounds only its maximum, and a volume
   * below 0 is read as 0.
   */
  readonly volume: number;
  /** The restrictions of speech, `restriction-type`, in the order written. */
  readonly restrictionTypes: readonly string[];
  /** What speech repeats of the candidate's typing, `none` by default. */
  readonly typingEcho: TypingEcho;
}

/**
 * The defaults of the settings of `spoken` the PNP XSD gives: 180 words
 * per minute, a pitch of 0.5, and a volume of 0.5.
 */
export const SPOKEN_DEFAULTS = { speechRate: 180, pitch: 0.5, volume: 0.5 };

/** The values of `typing-echo`. */
const TYPING_ECHOES: readonly TypingEcho[] = [
  "characters",
  "words",
  "characters-and-words",
  "none",
];

/** The settings of `spoken`, the `spoken` element of a PNP document. */
export function spokenSettings(spoken: Element): SpokenSettings {
  const typingEcho = childText(spoken, "typing-echo");
  return {
    speechRate:
      positiveOf(childText(spoken, "speech-rate")) ??
      SPOKEN_DEFAULTS.speechRate,
    pitch: numberOf(childText(spoken, "pitch")) ?? SPOKEN_DEFAULTS.pitch,
    volume: Math.max(
      0,
      numberOf(childText(spoken, "volume")) ?? SPOKEN_DEFAULTS.volume,
    ),
    restrictionTypes: [...spoken.children]
      .filter((setting) => setting.localName === "restriction-type")
      .map((setting) => setting.textContent.trim()),
    typingEcho: TYPING_ECHOES.find((echo) => echo === typingEcho) ?? "none",
  };
}
