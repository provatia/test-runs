/** What the text of a question, a part, or a passage plays, lacks, and says. */
import type { Sound } from "@provatia/platform-client";

import {
  filesIn,
  hasUndescribed,
  isBlank,
  nameOf,
  playedIn,
  wordsOf,
} from "../words.ts";
import type { Fault, Place } from "./asked.ts";

/** The most characters of a title that is made of a text. */
const MAX_TITLE = 100;

/** The sounds that `text` plays, each with what `sounds` state of it. */
export function soundsOf<Each extends Sound>(
  text: string,
  sounds: readonly Each[],
): readonly (Each | Sound)[] {
  return filesIn(text, "audio").map(
    (file) => sounds.find((sound) => sound.file === file) ?? { file },
  );
}

/** `sound` without what it states as `names`. */
export function without<Each extends Sound, Name extends keyof Each>(
  sound: Each,
  ...names: readonly Name[]
): Omit<Each, Name> {
  return Object.fromEntries(
    Object.entries(sound).filter(([name]) => !names.includes(name as Name)),
  ) as Omit<Each, Name>;
}

/**
 * What a question or a passage states of the sounds of `text`. Of one that
 * tests listening, `sounds` keep the transcript for an author who thinks again.
 */
export function statedSounds(
  text: string,
  sounds: readonly Sound[],
): readonly Sound[] {
  return soundsOf(text, sounds).map((sound) =>
    sound.tests_listening === true ? without(sound, "transcript") : sound,
  );
}

/** Whether `text` plays what it, or one of the texts `before` it, plays. */
function playsAgain(text: string, before: readonly string[]): boolean {
  return (["audio", "video"] as const).some((element) => {
    const played = playedIn(text, element);
    const files = new Set(before.flatMap((each) => filesIn(each, element)));
    return new Set([...files, ...played]).size < files.size + played.length;
  });
}

/**
 * What a text with `sounds` lacks, which may be empty where `isOptional`, and
 * plays nothing that one of the texts `before` it does.
 */
export function textFaults(
  text: string,
  sounds: readonly Sound[],
  place: Place,
  {
    isOptional = false,
    before = [],
  }: {
    readonly isOptional?: boolean;
    readonly before?: readonly string[];
  } = {},
): readonly Fault[] {
  const faults: Fault[] =
    isBlank(text) && !isOptional ? [{ kind: "text", at: place("text") }] : [];
  if (hasUndescribed(text)) {
    faults.push({ kind: "description", at: place("text") });
  }
  if (playsAgain(text, before)) {
    faults.push({ kind: "playedTwice", at: place("text") });
  }
  soundsOf(text, sounds).forEach(
    ({ tests_listening: isTested, transcript = "" }, index) => {
      const at = place(`sound-${String(index)}`);
      if (isTested === true) {
        return;
      }
      if (isBlank(transcript)) {
        faults.push({ kind: "transcript", at });
      }
      if (hasUndescribed(transcript)) {
        faults.push({ kind: "description", at });
      }
    },
  );
  return faults;
}

/** Whether `words` hold a letter or a digit, of which a title is made. */
function isSaying(words: string): boolean {
  return /[\p{L}\p{N}]/u.test(words);
}

/** Whether `text` says a word, of which the API makes a title. */
export function hasWords(text: string): boolean {
  return isSaying(wordsOf(text));
}

/** The first words of `words`, cut after one. */
function firstOf(words: string): string {
  const characters = Array.from(words);
  if (characters.length <= MAX_TITLE) {
    return words;
  }
  const end = characters.lastIndexOf(" ", MAX_TITLE);
  return characters.slice(0, end < 0 ? MAX_TITLE : end).join("");
}

/**
 * The title of a question whose text `text` says no word, of which the API
 * would make it: what its pictures show, or else what the first of `others`,
 * the texts of its parts, says or shows, or else its signs, such as those of
 * a pattern. It is `undefined` for a text of words, and where nothing is
 * there to name it by.
 */
export function titleFor(
  text: string,
  others: readonly string[],
): string | undefined {
  if (hasWords(text)) {
    return undefined;
  }
  const names = [text, ...others].map(nameOf).filter((name) => name !== "");
  const [name] = [...names.filter(isSaying), ...names];
  return name === undefined ? undefined : firstOf(name);
}
