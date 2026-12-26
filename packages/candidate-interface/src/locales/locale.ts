/**
 * The interface strings of the candidate interface: those of English, whose
 * names and shape every other language has.
 */
import type { ENGLISH } from "./english.ts";
import type { ENGLISH as FIRST } from "./first/english.ts";

/** A language of the candidate interface. */
export type Language = "en" | "id";

/**
 * The interface strings of the pages that the first load shows: the entry
 * page, and the one that says that a page could not be loaded.
 */
export type FirstStrings = typeof FIRST;

/** The interface strings of every page. */
export type Strings = typeof ENGLISH;

/** The interface strings `Held` in one language, by default those of every page. */
export interface Locale<Held = Strings> {
  /** The language of the strings, as a BCP 47 language tag. */
  readonly language: Language;
  readonly strings: Held;
}
