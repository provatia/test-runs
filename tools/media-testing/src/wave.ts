/**
 * Encoding sounds sampled one byte at a time as WAVE files, for the script
 * that writes the committed sounds of the repository's content and
 * fixtures and for the tests that play a sound of their own.
 */

/** The samples of a sound each second. */
export const SAMPLE_RATE = 8000;

/**
 * `samples`, 8-bit PCM of one channel at {@link SAMPLE_RATE}, as a WAVE
 * file: the RIFF header, a `fmt ` chunk of 16 bytes, and a `data` chunk.
 */
export function wave(samples: Uint8Array): Uint8Array<ArrayBuffer> {
  const file = new Uint8Array(44 + samples.length);
  const view = new DataView(file.buffer);
  const text = (offset: number, value: string) => {
    file.set(new TextEncoder().encode(value), offset);
  };
  text(0, "RIFF");
  view.setUint32(4, 36 + samples.length, true);
  text(8, "WAVEfmt ");
  view.setUint32(16, 16, true);
  // The format 1, PCM, in one channel.
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, SAMPLE_RATE, true);
  // Bytes each second, bytes in a frame of every channel, and bits a sample.
  view.setUint32(28, SAMPLE_RATE, true);
  view.setUint16(32, 1, true);
  view.setUint16(34, 8, true);
  text(36, "data");
  view.setUint32(40, samples.length, true);
  file.set(samples, 44);
  return file;
}
