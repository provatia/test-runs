import { onTestFinished, vi } from "vitest";

/** What speech synthesis was given to speak. */
export interface Spoken {
  readonly text: string;
  /** The tag of the language that a voice was asked for. */
  readonly language: string;
  /** The voice given, where the browser was not to choose one. */
  readonly voice: SpeechSynthesisVoice | undefined;
  readonly rate: number;
  readonly pitch: number;
  readonly volume: number;
}

/** The languages of the voices of a device that lacks none of the tests'. */
const LANGUAGES = ["en-GB", "id_ID", "ar-SA", "de-DE", "fr-FR", "ja-JP"];

/**
 * Records what the page gives speech synthesis to speak until the test
 * finishes, each utterance ending at once, as if spoken, on a device with
 * voices for `languages`, in a browser that has a service on the network speak
 * those of `remote`, which it lists first.
 */
export function recordSpeech(
  languages = LANGUAGES,
  remote: readonly string[] = [],
): Spoken[] {
  const spoken: Spoken[] = [];
  const voicesOf = (tags: readonly string[], localService: boolean) =>
    tags.map((lang) => ({ lang, localService }) as SpeechSynthesisVoice);
  const listing = vi
    .spyOn(speechSynthesis, "getVoices")
    .mockReturnValue([
      ...voicesOf(remote, false),
      ...voicesOf(languages, true),
    ]);
  onTestFinished(() => listing.mockRestore());
  // An utterance takes no voice but those of the browser.
  const given = new WeakMap<SpeechSynthesisUtterance, SpeechSynthesisVoice>();
  const giving = vi
    .spyOn(SpeechSynthesisUtterance.prototype, "voice", "set")
    .mockImplementation(function (this: SpeechSynthesisUtterance, voice) {
      if (voice !== null) {
        given.set(this, voice);
      }
    });
  onTestFinished(() => giving.mockRestore());
  const speaking = vi
    .spyOn(speechSynthesis, "speak")
    .mockImplementation((utterance) => {
      spoken.push({
        text: utterance.text,
        language: utterance.lang,
        voice: given.get(utterance),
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
