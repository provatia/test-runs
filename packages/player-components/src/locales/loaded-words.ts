import type { ReactiveControllerHost } from "lit";

import type { Locale, Strings } from "./locale.js";
import { type ShippedWords, shippedWords } from "./selection.js";

/** The groups of words that a locale may leave to be loaded. */
type LoadedGroup = {
  [Group in keyof Strings]-?: undefined extends Strings[Group] ? Group : never;
}[keyof Strings];

/** A locale with the words of `Group`. */
export type LocaleWith<Group extends LoadedGroup> = Locale & {
  readonly strings: Required<Pick<Strings, Group>>;
};

/**
 * The locale of the component `host` with the words of `group`, which it
 * loads as the component first shows them, and updates it.
 */
export class LoadedWords<Group extends LoadedGroup> {
  readonly #host: ReactiveControllerHost & { readonly locale: Locale };
  readonly #group: Group;
  readonly #shipped: ShippedWords<Required<Strings>[Group]>;
  /** The locale whose words are loaded or loading. */
  #asked: Locale | undefined;
  #locale: LocaleWith<Group> | undefined;
  #loading: Promise<void> = Promise.resolve();

  constructor(
    host: ReactiveControllerHost & { readonly locale: Locale },
    group: Group,
    shipped: ShippedWords<Required<Strings>[Group]>,
  ) {
    this.#host = host;
    this.#group = group;
    this.#shipped = shipped;
  }

  /** Settles once the words last asked for have loaded, or have failed to. */
  get loading(): Promise<void> {
    return this.#loading;
  }

  /**
   * The locale of the host with the words. Until they have loaded, the
   * locale shown before, if any, so that what the candidate types into the
   * component stays; where they do not load, as without a connection, the
   * component asks again with its next update, or once the network is back.
   */
  locale(): LocaleWith<Group> | undefined {
    const { locale } = this.#host;
    if (this.#asked !== locale) {
      this.#asked = locale;
      this.#loading = this.#load(locale);
    }
    return this.#locale;
  }

  async #load(locale: Locale): Promise<void> {
    try {
      const words = await shippedWords(locale, this.#group, this.#shipped);
      if (this.#asked === locale) {
        this.#locale = {
          ...locale,
          strings: { ...locale.strings, [this.#group]: words },
        } as LocaleWith<Group>;
        this.#host.requestUpdate();
      }
    } catch {
      if (this.#asked === locale) {
        this.#asked = undefined;
        window.addEventListener(
          "online",
          () => {
            this.#host.requestUpdate();
          },
          { once: true },
        );
      }
    }
  }
}
