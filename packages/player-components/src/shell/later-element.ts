import { LATER_WORDS } from "../locales/later-words.js";
import { LoadedWords, type LocaleWith } from "../locales/loaded-words.js";
import { LocalizedElement } from "../localized-element.js";

/**
 * A component that no first question needs, whose words load with it: it
 * renders nothing until they are there.
 */
export abstract class LaterElement extends LocalizedElement {
  readonly #words = new LoadedWords(this, "later", LATER_WORDS);

  /** The locale the component renders in, once its words have loaded. */
  protected get localeShown(): LocaleWith<"later"> | undefined {
    return this.#words.locale();
  }

  /** Settles once the component shows its words, where they load. */
  protected override async getUpdateComplete(): Promise<boolean> {
    await super.getUpdateComplete();
    await this.#words.loading;
    return super.getUpdateComplete();
  }
}
