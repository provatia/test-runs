/**
 * The confirmation of a final answer: in an item whose first option chosen
 * is its final answer, as the kernel's item view says, an option the
 * candidate chooses is given only once they confirm it by a control that
 * names it, as WCAG 2.2 success criterion 3.3.4 asks of a response that
 * cannot be changed; then the item shows the option chosen and no other
 * that can be (`specs/player/shell` "Answer final once chosen"). It loads
 * with the first such item.
 */
import type { ItemKey, QtiValue, ResponseId } from "@provatia/kernel-client";
import { html, nothing } from "lit";

import { valuesOf } from "../content/response-values.js";
import { ResponseChangedEvent } from "../events.js";
import type { InteractionComponent } from "../interactions/renderer.js";
import { textAlternativeOf } from "../interactions/text-alternative.js";
import { LoadedWords } from "../locales/loaded-words.js";
import type { ProvatiaItem } from "./item.js";

/** An option that waits for its confirmation. */
interface Chosen {
  /** The item it answers. */
  readonly key: ItemKey | undefined;
  readonly response: ResponseId;
  readonly value: QtiValue;
  /** Its text, or its place among the options where it has none. */
  readonly option: string | number;
}

/**
 * The option that `value` chooses in the choice interaction `interaction`, by
 * its text, or by its place where it has none, as a picture without an
 * alternative; undefined where it chooses none.
 */
function optionOf(
  interaction: Element,
  value: QtiValue,
): string | number | undefined {
  const options = [...interaction.querySelectorAll("qti-simple-choice")];
  const place = options.findIndex(
    (option) =>
      option.getAttribute("identifier") === valuesOf(value, "identifier")[0],
  );
  const option = options[place];
  return option && (textAlternativeOf(option) || place + 1);
}

/**
 * Holds the response the candidate chooses in `item` until they confirm
 * it, and makes it final then.
 */
export class FinalAnswer {
  readonly #item: ProvatiaItem;
  readonly #words: LoadedWords<"finalAnswer">;
  #chosen: Chosen | undefined;

  private constructor(item: ProvatiaItem, words: LoadedWords<"finalAnswer">) {
    this.#item = item;
    this.#words = words;
    item.renderRoot.addEventListener(
      ResponseChangedEvent.type,
      (event) => {
        if (event instanceof ResponseChangedEvent) {
          this.#hold(event);
        }
      },
      { capture: true },
    );
  }

  /**
   * The confirmation of `item`, once the words of its locale have loaded;
   * rejects where they do not load.
   */
  static async of(item: ProvatiaItem): Promise<FinalAnswer> {
    const words = new LoadedWords(item, "finalAnswer", {
      en: async () =>
        (await import("../locales/final-answer-english.js"))
          .ENGLISH_FINAL_ANSWER,
      id: async () =>
        (await import("../locales/final-answer-indonesian.js"))
          .INDONESIAN_FINAL_ANSWER,
    });
    words.locale();
    await words.loading;
    if (words.locale() === undefined) {
      throw new Error("the words of the confirmation did not load");
    }
    return new FinalAnswer(item, words);
  }

  /**
   * The choice of the response `identifier` that waits for its
   * confirmation, which the item keeps showing until then.
   */
  waiting(identifier: ResponseId): QtiValue | undefined {
    const waiting = this.#waiting;
    return waiting?.response === identifier ? waiting.value : undefined;
  }

  /**
   * Says at the question that its answer is final once chosen, offers the
   * confirmation of the option chosen, and then says that it is final.
   */
  template() {
    const { finalOnceChosen, answered, status, readOnly } = this.#item;
    const locale = this.#words.locale();
    if (
      !finalOnceChosen ||
      locale === undefined ||
      (status !== "interacting" && !answered)
    ) {
      return nothing;
    }
    const words = locale.strings.finalAnswer;
    const waiting = this.#waiting;
    return html`<div
      part="final-answer"
      class="provatia-notice"
      lang=${locale.language}
    >
      <span role="status" tabindex="-1"
        >${answered ? words.final : words.notice}</span
      >
      ${
        waiting === undefined || readOnly
          ? nothing
          : html`<button
              class="provatia-button"
              data-variant="primary"
              @click=${() => this.#confirm(waiting)}
            >
              ${words.confirm(waiting.option)}
            </button>`
      }
    </div>`;
  }

  /**
   * The option of the item shown that waits for its confirmation, for as long
   * as the item can still be answered.
   */
  get #waiting(): Chosen | undefined {
    const { itemKey, status, answered } = this.#item;
    return this.#chosen?.key === itemKey &&
      status === "interacting" &&
      !answered
      ? this.#chosen
      : undefined;
  }

  /**
   * Keeps the choice `event` reports from the host until the candidate
   * confirms it.
   */
  #hold(event: ResponseChangedEvent): void {
    const item = this.#item;
    if (!item.finalOnceChosen || event.target === item) {
      return;
    }
    event.stopImmediatePropagation();
    const { interaction } = event.composedPath()[0] as InteractionComponent;
    const { identifier: response, value } = event;
    const option = optionOf(interaction, value);
    this.#chosen =
      option === undefined
        ? undefined
        : { key: item.itemKey, response, value, option };
    item.requestUpdate();
  }

  /**
   * Gives `chosen` as the final answer, and moves the focus from the control,
   * which goes, to the words that say the answer is final, where it would
   * otherwise be lost to the page.
   */
  #confirm({ response, value }: Chosen): void {
    const item = this.#item;
    this.#chosen = undefined;
    item.dispatchEvent(new ResponseChangedEvent(response, value));
    item.requestUpdate();
    void item.updateComplete
      // What of the item does not load is told of by its event.
      .catch(() => undefined)
      .then(() => {
        item.renderRoot
          .querySelector<HTMLElement>('[part="final-answer"] [role="status"]')
          ?.focus();
      });
  }
}
