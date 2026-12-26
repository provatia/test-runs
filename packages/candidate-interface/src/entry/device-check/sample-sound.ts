/**
 * The sample sound of the device check, as a file the page makes itself: an
 * audio element plays files alone, and one from memory needs no request.
 */

/** The notes of the sound, in hertz: C5, E5, and G5. */
const NOTES = [523.25, 659.25, 783.99];

/** The seconds each note lasts. */
const NOTE_SECONDS = 0.4;

/** How long the sound lasts, in seconds. */
export const SAMPLE_SOUND_SECONDS = NOTES.length * NOTE_SECONDS;

/**
 * The height of the waves at full volume, from 0 to 1: the sound measures
 * -17.6 LUFS by it, near the -18 that AES TD1008 recommends for speech, since
 * a candidate sets by it the volume in which recordings then play.
 */
const LOUDNESS = 0.2;

/**
 * The seconds in which the sound rises and falls, so that it starts and
 * stops without a click.
 */
const EDGE_SECONDS = 0.05;

/** The samples of a second, many times the highest note. */
const SAMPLE_RATE = 16_000;

/** The sound, as a WAVE file of 16-bit PCM in one channel. */
export function sampleSound(): Blob {
  const samples = new Int16Array(
    Math.round(SAMPLE_SOUND_SECONDS * SAMPLE_RATE),
  );
  let phase = 0;
  samples.forEach((_, index) => {
    const note = NOTES[Math.floor(index / SAMPLE_RATE / NOTE_SECONDS)] ?? 0;
    phase += (2 * Math.PI * note) / SAMPLE_RATE;
    const fromEnd = Math.min(index, samples.length - 1 - index) / SAMPLE_RATE;
    const envelope = Math.min(1, fromEnd / EDGE_SECONDS);
    samples[index] = 0x7fff * LOUDNESS * envelope * Math.sin(phase);
  });
  // Typed arrays hold the order of bytes of the processor, the little-endian
  // of the format on each that runs a browser of today.
  return new Blob(
    [
      "RIFF",
      Uint32Array.of(36 + samples.byteLength),
      "WAVEfmt ",
      // The bytes of this chunk; PCM, and one channel; the samples and the
      // bytes of a second; the bytes and the bits of a sample.
      Uint32Array.of(16),
      Uint16Array.of(1, 1),
      Uint32Array.of(SAMPLE_RATE, 2 * SAMPLE_RATE),
      Uint16Array.of(2, 16),
      "data",
      Uint32Array.of(samples.byteLength),
      samples,
    ],
    { type: "audio/wav" },
  );
}
