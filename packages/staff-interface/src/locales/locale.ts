/**
 * The interface strings of the staff interface: those of English, whose
 * names and shape every other language has.
 */
import type { Locale as ApiLocale } from "@provatia/platform-client";

import type { ENGLISH } from "./english.ts";

/** A language of the staff interface, as the API names it. */
export type Language = ApiLocale;

/** The interface strings, in one language. */
export type Strings = typeof ENGLISH;

/** The interface strings of one language. */
export interface Locale {
  readonly language: Language;
  readonly strings: Strings;
}
