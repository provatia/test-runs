/** The sample sound of the device check. */
import { soundOf } from "@provatia/player-components/tone";

/** The notes of the sound, in hertz: C5, E5, and G5. */
const NOTES = [523.25, 659.25, 783.99];

/** The seconds each note lasts. */
const NOTE_SECONDS = 0.4;

/** How long the sound lasts, in seconds. */
export const SAMPLE_SOUND_SECONDS = NOTES.length * NOTE_SECONDS;

/** The sound, as a file. */
export function sampleSound(): Blob {
  return soundOf(NOTES, NOTE_SECONDS);
}
