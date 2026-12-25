import { LATER_WORDS } from "../locales/later-words.js";
import { LoadedWords } from "../locales/loaded-words.js";
import { WordedElement } from "./worded-element.js";

/** A component that no first question needs. */
export abstract class LaterElement extends WordedElement<"later"> {
  protected readonly words = new LoadedWords(this, "later", LATER_WORDS);
}
