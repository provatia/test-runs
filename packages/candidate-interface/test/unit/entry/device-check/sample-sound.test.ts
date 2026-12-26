import { expect, test } from "vitest";

import {
  SAMPLE_SOUND_SECONDS,
  sampleSound,
} from "../../../../src/entry/device-check/sample-sound.ts";

test("the sample sound is a WAVE file of three notes, which starts and ends in silence, at 20% of the full scale", async () => {
  const file = new DataView(await sampleSound().arrayBuffer());
  const text = (offset: number) =>
    String.fromCharCode(
      ...[0, 1, 2, 3].map((index) => file.getUint8(offset + index)),
    );
  expect([text(0), text(8), text(12), text(36)]).toEqual([
    "RIFF",
    "WAVE",
    "fmt ",
    "data",
  ]);
  expect(file.getUint32(4, true)).toBe(file.byteLength - 8);
  const bytes = file.getUint32(40, true);
  expect(bytes).toBe(file.byteLength - 44);
  expect(bytes / file.getUint32(28, true)).toBeCloseTo(SAMPLE_SOUND_SECONDS);

  const samples = Array.from({ length: bytes / 2 }, (_, index) =>
    file.getInt16(44 + 2 * index, true),
  );
  const rate = file.getUint32(24, true);
  /** The hertz of the sound from `from` to `to`, in seconds. */
  const pitch = (from: number, to: number) => {
    const part = samples.slice(from * rate, to * rate);
    const rises = part.filter(
      (sample, index) => sample >= 0 && (part[index - 1] ?? 0) < 0,
    );
    return rises.length / (to - from);
  };
  expect(Math.abs(pitch(0.1, 0.3) - 523)).toBeLessThan(5);
  expect(Math.abs(pitch(0.5, 0.7) - 659)).toBeLessThan(5);
  expect(Math.abs(pitch(0.9, 1.1) - 784)).toBeLessThan(5);
  expect(samples.at(0)).toBe(0);
  expect(samples.at(-1)).toBe(0);
  const loudest = samples.reduce((most, one) => Math.max(most, one), 0);
  expect(loudest / 0x7fff).toBeCloseTo(0.2, 2);
});
