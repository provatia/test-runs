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

/** The languages of the voices of a device that lacks none of the tests'. */
const LANGUAGES = ["en-GB", "id_ID", "ar-SA", "de-DE", "fr-FR", "ja-JP"];

/**
 * Records what the page gives speech synthesis to speak until the test
 * finishes, each utterance ending at once, as if spoken, on a device with
 * voices for `languages`.
 */
export function recordSpeech(languages = LANGUAGES): Spoken[] {
  const spoken: Spoken[] = [];
  const listing = vi
    .spyOn(speechSynthesis, "getVoices")
    .mockReturnValue(
      languages.map((lang) => ({ lang }) as SpeechSynthesisVoice),
    );
  onTestFinished(() => listing.mockRestore());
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
