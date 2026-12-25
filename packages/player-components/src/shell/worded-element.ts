import type {
  LoadedGroup,
  LoadedWords,
  LocaleWith,
} from "../locales/loaded-words.js";
import { LocalizedElement } from "../localized-element.js";

/**
 * A component whose words of `Group` load with it: it renders nothing until
 * they are there.
 */
export abstract class WordedElement<
  Group extends LoadedGroup,
> extends LocalizedElement {
  /** The words the component loads. */
  protected abstract readonly words: LoadedWords<Group>;

  /** The locale the component renders in, once its words have loaded. */
  protected get localeShown(): LocaleWith<Group> | undefined {
    return this.words.locale();
  }

  /** Settles once the component shows its words, where they load. */
  protected override async getUpdateComplete(): Promise<boolean> {
    await super.getUpdateComplete();
    await this.words.loading;
    return super.getUpdateComplete();
  }
}
