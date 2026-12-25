/** Silence, standing in for a recording that no server of a test holds. */
import { SAMPLE_RATE, wave } from "@provatia/media-testing/wave";

/** The address of a WAVE file of `seconds` of silence. */
export function silence(seconds: number): string {
  const samples = new Uint8Array(Math.round(seconds * SAMPLE_RATE)).fill(128);
  return URL.createObjectURL(new Blob([wave(samples)], { type: "audio/wav" }));
}
