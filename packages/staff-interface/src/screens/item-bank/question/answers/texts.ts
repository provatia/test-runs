/** What the text of a question, a part, or a passage plays, lacks, and says. */
import type { Sound } from "@provatia/platform-client";

import { filesIn, hasUndescribed, isBlank, rootOf } from "../words.ts";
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

/** What a text with `sounds` lacks, which may be empty where `isOptional`. */
export function textFaults(
  text: string,
  sounds: readonly Sound[],
  place: Place,
  isOptional = false,
): readonly Fault[] {
  const faults: Fault[] =
    isBlank(text) && !isOptional ? [{ kind: "text", at: place("text") }] : [];
  if (hasUndescribed(text)) {
    faults.push({ kind: "description", at: place("text") });
  }
  soundsOf(text, sounds).forEach(
    ({ tests_listening: isTested, transcript = "" }, index) => {
      if (isTested !== true && isBlank(transcript)) {
        faults.push({
          kind: "transcript",
          at: place(`sound-${String(index)}`),
        });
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
  return isSaying(rootOf(text).textContent);
}

/** The first words of `words`, cut after one. */
function firstOf(words: string): string {
  const characters = Array.from(words.trim().replaceAll(/\s+/g, " "));
  const cut = characters.slice(0, MAX_TITLE).join("");
  const end = cut.lastIndexOf(" ");
  return characters.length <= MAX_TITLE || end < 0 ? cut : cut.slice(0, end);
}

/**
 * The title of a question whose text `text` says no word, of which the API
 * would make it: what its first picture shows, or else what the first of
 * `others`, the texts of its parts, says or shows. It is `undefined` for a
 * text of words, and where nothing says one.
 */
export function titleFor(
  text: string,
  others: readonly string[],
): string | undefined {
  if (hasWords(text)) {
    return undefined;
  }
  const said = [text, ...others]
    .flatMap((markup) => {
      const root = rootOf(markup);
      return [
        root.textContent,
        ...[...root.querySelectorAll("img[alt]")].map(
          (picture) => picture.getAttribute("alt") ?? "",
        ),
      ];
    })
    .find(isSaying);
  return said === undefined ? undefined : firstOf(said);
}
