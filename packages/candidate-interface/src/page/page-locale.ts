/**
 * The locale of a page that anyone opens, the score board and the lookup
 * page of score reports: the one chosen in the tab, or the browser's.
 */
import {
  nothing,
  type ReactiveController,
  type ReactiveControllerHost,
  type TemplateResult,
} from "lit";

import { LOCALES } from "../locales/load.ts";
import type { Language, Locale } from "../locales/locale.ts";
import { chosenLanguage, keepLanguage, languageChoice } from "./language.ts";
import { tabStorage } from "./tab-storage.ts";

/** The locale of the page `host` shows, and the choice of its language. */
export class PageLocale implements ReactiveController {
  readonly #host: ReactiveControllerHost;
  readonly #titleIn: (language: Language) => string;
  readonly #storage = tabStorage();
  #locale: Locale | undefined;

  /** `titleIn` gives the title of the page in a language. */
  constructor(
    host: ReactiveControllerHost,
    titleIn: (language: Language) => string,
  ) {
    this.#host = host;
    this.#titleIn = titleIn;
    host.addController(this);
  }

  /** The locale, once it has loaded. */
  get value(): Locale | undefined {
    return this.#locale;
  }

  hostConnected(): void {
    void this.#load(chosenLanguage(this.#storage, navigator.languages));
  }

  /** The choice of the language of the page. */
  choice(): TemplateResult | typeof nothing {
    return this.#locale === undefined
      ? nothing
      : languageChoice(this.#locale, (chosen) => {
          keepLanguage(this.#storage, chosen);
          void this.#load(chosen);
        });
  }

  async #load(language: Language): Promise<void> {
    const locale = await LOCALES[language]();
    this.#locale = locale;
    document.documentElement.lang = language;
    document.title = `${this.#titleIn(language)} – ${locale.strings.product}`;
    this.#host.requestUpdate();
  }
}
