import {
  SPOKEN_DEFAULTS,
  type SpokenSettings,
  spokenSettings,
} from "./spoken-settings.js";

/**
 * What the candidate typed into a field, as the typing echo reads it: the
 * text one input inserted, and the field's text before the caret without
 * it.
 */
export interface Typing {
  readonly typed: string;
  readonly before: string;
}

/**
 * An utterance of `text`, in `language`, a BCP 47 language tag, for the
 * browser's speech synthesis, which chooses a voice of that language, at
 * the rate, pitch, and volume `spoken` gives: the rate and the pitch
 * relative to the defaults of the PNP XSD, 180 words per minute and 0.5,
 * which the utterance's defaults of 1 stand for (Web Speech API,
 * `SpeechSynthesisUtterance`), and the volume as given. Without a
 * language, the utterance takes the page's.
 */
function utteranceOf(
  text: string,
  language: string | undefined,
  spoken: SpokenSettings,
): SpeechSynthesisUtterance {
  const utterance = new SpeechSynthesisUtterance(text);
  if (language !== undefined) {
    utterance.lang = language;
  }
  utterance.rate = spoken.speechRate / SPOKEN_DEFAULTS.speechRate;
  utterance.pitch = spoken.pitch / SPOKEN_DEFAULTS.pitch;
  utterance.volume = spoken.volume;
  return utterance;
}

/**
 * Speaks `text`, in `language`, with the browser's speech synthesis at the
 * settings of `spoken`; resolves once it is spoken, cannot be, or `signal`
 * aborts it, which cancels the synthesis.
 */
export function speak(
  text: string,
  language: string | undefined,
  spoken: SpokenSettings,
  signal?: AbortSignal,
): Promise<void> {
  return new Promise((resolve) => {
    const utterance = utteranceOf(text, language, spoken);
    const cancel = () => {
      speechSynthesis.cancel();
      resolve();
    };
    // A text the synthesis cannot speak is passed over, as one spoken is,
    // and the reading goes on to the next.
    const finish = () => {
      signal?.removeEventListener("abort", cancel);
      resolve();
    };
    utterance.addEventListener("end", finish);
    utterance.addEventListener("error", finish);
    signal?.addEventListener("abort", cancel, { once: true });
    speechSynthesis.speak(utterance);
  });
}

/**
 * An apostrophe, typewriter or typographic, which joins the parts of a word
 * such as "don't" rather than completing it.
 */
const APOSTROPHE = /['\u2019]/u;

/**
 * The word that ends at the caret, letters and digits whose parts
 * apostrophes may join, before an apostrophe that may end it, as in
 * "planets'".
 */
const WORD_BEFORE_CARET =
  /[\p{L}\p{N}]+(?:['\u2019][\p{L}\p{N}]+)*(?=['\u2019]?$)/u;

/**
 * Speaks, in `language` and as `element`, the `spoken` of a PNP document,
 * gives the typing echo, what `typing` echoes: the character typed, the word
 * before the caret that it completed by typing a space or a punctuation mark
 * other than an apostrophe, or both, and nothing for an echo of `none`.
 */
export function echoTyping(
  typing: Typing,
  language: string | undefined,
  element: Element,
): void {
  const spoken = spokenSettings(element);
  const { typingEcho } = spoken;
  const { typed, before } = typing;
  if (typed === "" || typingEcho === "none") {
    return;
  }
  // An echo is spoken as the candidate types on, so nothing waits for it.
  const echo = (text: string) => void speak(text, language, spoken);
  if (typingEcho !== "words" && !/\s/u.test(typed)) {
    echo(typed);
  }
  if (
    typingEcho !== "characters" &&
    /[\s\p{P}]/u.test(typed) &&
    !APOSTROPHE.test(typed)
  ) {
    const word = WORD_BEFORE_CARET.exec(before);
    if (word !== null) {
      echo(word[0]);
    }
  }
}
