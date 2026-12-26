import { onTestFinished, vi } from "vitest";

/** What speech synthesis was given to speak. */
export interface Spoken {
  readonly text: string;
  /** The tag of the language that a voice was asked for. */
  readonly language: string;
  readonly rate: number;
  readonly pitch: number;
  readonly volume: number;
}

/**
 * Records what the page gives speech synthesis to speak until the test
 * finishes, each utterance ending at once, as if spoken.
 */
export function recordSpeech(): Spoken[] {
  const spoken: Spoken[] = [];
  const speaking = vi
    .spyOn(speechSynthesis, "speak")
    .mockImplementation((utterance) => {
      spoken.push({
        text: utterance.text,
        language: utterance.lang,
        rate: utterance.rate,
        pitch: utterance.pitch,
        volume: utterance.volume,
      });
      queueMicrotask(() => {
        utterance.dispatchEvent(new Event("end"));
      });
    });
  onTestFinished(() => speaking.mockRestore());
  return spoken;
}
