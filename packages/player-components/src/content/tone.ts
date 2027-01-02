/**
 * Sounds as files that the page makes itself: an audio element plays files
 * alone, and one from memory needs no request. An iPhone set to silent plays
 * an audio element, and mutes the Web Audio API (WebKit bug 237322).
 */

/**
 * The height of the waves at full volume, from 0 to 1: the sound of the device
 * check measures -17.6 LUFS by it, near the -18 that AES TD1008 recommends for
 * speech, since a candidate sets by it the volume in which recordings then play.
 */
const LOUDNESS = 0.2;

/** The seconds in which a sound rises and falls, so that it does not click. */
const EDGE_SECONDS = 0.05;

/** The samples of a second, many times the highest note. */
const SAMPLE_RATE = 16_000;

/** The tone before a recording: its note, in hertz, and its seconds. */
const TONE = { note: 1000, seconds: 0.2 };

/**
 * How long past its own length the tone may take to end, after which what
 * waits for it goes on: a browser without a sound output never ends one.
 */
const LATE_MILLISECONDS = 800;

/**
 * The `notes`, in hertz, one after the other, each for `seconds`, as a WAVE
 * file of 16-bit PCM in one channel.
 */
export function soundOf(notes: readonly number[], seconds: number): Blob {
  const samples = new Int16Array(
    Math.round(notes.length * seconds * SAMPLE_RATE),
  );
  let phase = 0;
  samples.forEach((_, index) => {
    const note = notes[Math.floor(index / SAMPLE_RATE / seconds)] ?? 0;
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

/**
 * Plays the short tone after which a microphone records. Resolves once it has
 * ended, or where the browser does not play it.
 */
export async function playTone(): Promise<void> {
  const url = URL.createObjectURL(soundOf([TONE.note], TONE.seconds));
  const tone = new Audio(url);
  await new Promise<void>((resolve) => {
    const end = () => {
      resolve();
    };
    tone.addEventListener("ended", end);
    setTimeout(end, TONE.seconds * 1000 + LATE_MILLISECONDS);
    tone.play().catch(end);
  });
  tone.pause();
  URL.revokeObjectURL(url);
}
