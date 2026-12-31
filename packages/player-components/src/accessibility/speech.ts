import { localeOf } from "./languages.js";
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
 * browser's speech synthesis, by `voice` or, without one, by a voice of that
 * language that the browser chooses, at the rate, pitch, and volume `spoken`
 * gives: the rate and the pitch relative to the defaults of the PNP XSD, 180
 * words per minute and 0.5, which the utterance's defaults of 1 stand for (Web
 * Speech API, `SpeechSynthesisUtterance`), and the volume as given. Without a
 * language, the utterance takes the page's.
 */
function utteranceOf(
  text: string,
  language: string | undefined,
  voice: SpeechSynthesisVoice | undefined,
  spoken: SpokenSettings,
): SpeechSynthesisUtterance {
  const utterance = new SpeechSynthesisUtterance(text);
  if (language !== undefined) {
    utterance.lang = language;
  }
  if (voice !== undefined) {
    utterance.voice = voice;
  }
  utterance.rate = spoken.speechRate / SPOKEN_DEFAULTS.speechRate;
  utterance.pitch = spoken.pitch / SPOKEN_DEFAULTS.pitch;
  utterance.volume = spoken.volume;
  return utterance;
}

/**
 * How long a browser may take to list the voices of the device, in
 * milliseconds: Chromium lists none until it has asked the system for them.
 * Chrome and Edge list those of a service on the network first, and those of
 * the device up to 760 ms after, as measured on macOS in versions 159.
 */
const VOICES_MILLISECONDS = 2_000;

/** Whether a browser that lists no voice of the device has had that time. */
let hasWaited = false;

/** The errors of a synthesis without a voice for what it was given. */
const VOICELESS = new Set([
  "language-unavailable",
  "synthesis-unavailable",
  "voice-unavailable",
]);

/**
 * The language of `tag`, without its script and its region: Android writes
 * `id_ID`, and an older one `in` for Indonesian; a voice of Norwegian is one of
 * either way of writing it.
 */
function spokenLanguage(tag: string): string {
  const language = localeOf(tag.replaceAll("_", "-"))?.language ?? tag;
  return /^n[bn]$/.test(language) ? "no" : language;
}

/** The language of `tag` as it is written there. */
function writtenLanguage(tag: string): string | undefined {
  return tag.toLowerCase().split(/[-_]/)[0];
}

/** Whether the browser lists a voice of the device. */
function listsOwn(): boolean {
  return speechSynthesis.getVoices().some(({ localService }) => localService);
}

/**
 * Resolves once the browser lists voices of the device, has had its time, or on
 * `signal`.
 */
async function listed(signal: AbortSignal | undefined): Promise<void> {
  if (hasWaited || listsOwn()) {
    return;
  }
  await new Promise<void>((resolve) => {
    const done = () => {
      // eslint-disable-next-line @typescript-eslint/no-use-before-define -- the timer and the listeners each end the others
      clearTimeout(waited);
      // eslint-disable-next-line @typescript-eslint/no-use-before-define -- as above
      speechSynthesis.removeEventListener("voiceschanged", look);
      signal?.removeEventListener("abort", done);
      resolve();
    };
    const look = () => {
      if (listsOwn()) {
        done();
      }
    };
    const waited = setTimeout(() => {
      hasWaited = true;
      done();
    }, VOICES_MILLISECONDS);
    speechSynthesis.addEventListener("voiceschanged", look);
    signal?.addEventListener("abort", done);
  });
}

/**
 * The voice to give a text in `language`, or in none that it states: `null`
 * where the device has none, as a browser takes a voice of another language
 * then, and reads Indonesian by the rules of English. A voice that is no
 * `localService` is one of a service on the network (Web Speech API,
 * `SpeechSynthesisVoice`), which would be sent the text, and counts for none.
 * `undefined` where the browser may choose, as it knows the voice that the user
 * prefers: it lists none, or none of the language but those of the device, one
 * of them by the name that the text gives the language. A browser may not know
 * a voice of `nb` for one of `no`, and then take any.
 */
function voiceFor(
  language: string | undefined,
): SpeechSynthesisVoice | null | undefined {
  const voices = speechSynthesis.getVoices();
  const speaking =
    language === undefined
      ? voices
      : voices.filter(
          ({ lang }) => spokenLanguage(lang) === spokenLanguage(language),
        );
  const own = speaking.filter(({ localService }) => localService);
  const isKnown =
    language === undefined ||
    own.some(({ lang }) => writtenLanguage(lang) === writtenLanguage(language));
  if (
    voices.length === 0 ||
    (own.length > 0 && own.length === speaking.length && isKnown)
  ) {
    return undefined;
  }
  return (
    own.find(({ lang }) => lang.replaceAll("_", "-") === language) ??
    own.find((voice) => voice.default) ??
    own[0] ??
    null
  );
}

/**
 * Speaks `text`, in `language`, with the browser's speech synthesis at the
 * settings of `spoken`; resolves once it is spoken, cannot be, or `signal`
 * aborts it, which cancels the synthesis, and with `false` where the device
 * has no voice for it.
 */
export async function speak(
  text: string,
  language: string | undefined,
  spoken: SpokenSettings,
  signal?: AbortSignal,
): Promise<boolean> {
  await listed(signal);
  if (signal?.aborted === true) {
    return true;
  }
  const voice = voiceFor(language);
  if (voice === null) {
    return false;
  }
  return new Promise((resolve) => {
    const utterance = utteranceOf(text, language, voice, spoken);
    const cancel = () => {
      speechSynthesis.cancel();
      resolve(true);
    };
    // A text that the synthesis fails to speak is passed over, as one spoken
    // is, and the reading goes on to the next.
    const finish = (event: Event) => {
      signal?.removeEventListener("abort", cancel);
      const { error } = event as Partial<SpeechSynthesisErrorEvent>;
      resolve(error === undefined || !VOICELESS.has(error));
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
 * gives the typing echo, what `typing` echoes: the character typed, unless it
 * is a space, the word before the caret that it completed by typing a space or a
 * punctuation mark other than an apostrophe, or both, and nothing for an echo of
 * `none`.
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
