/**
 * The language of a page that anyone opens, the score board and the lookup
 * page of score reports: the one chosen in the tab, or the browser's.
 */
import type { TemplateResult } from "lit";

import type { Language } from "../locales/locale.ts";
import { chosenLanguage, keepLanguage, languageChoice } from "./language.ts";
import { tabStorage } from "./tab-storage.ts";
import { nameDocument } from "./title.ts";

/** The language of such a page, and the choice of it. */
export class PageLanguage {
  readonly #titleIn: (language: Language) => string;
  readonly #redraw: () => void;
  readonly #storage = tabStorage();
  #shown = chosenLanguage(this.#storage, navigator.languages);

  /**
   * `titleIn` gives the title of the page in a language, and `redraw` draws
   * it in another.
   */
  constructor(titleIn: (language: Language) => string, redraw: () => void) {
    this.#titleIn = titleIn;
    this.#redraw = redraw;
    nameDocument(this.#shown, titleIn(this.#shown));
  }

  /** The language the page is shown in. */
  get shown(): Language {
    return this.#shown;
  }

  /** The choice of the language of the page. */
  choice(): TemplateResult {
    return languageChoice(this.#shown, (chosen) => {
      this.#shown = chosen;
      keepLanguage(this.#storage, chosen);
      nameDocument(chosen, this.#titleIn(chosen));
      this.#redraw();
    });
  }
}
