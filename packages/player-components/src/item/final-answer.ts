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

import { ON_ONE_LINE } from "../content/formula-on-one-line.js";
import { valuesOf } from "../content/response-values.js";
import { ResponseChangedEvent } from "../events.js";
import type { InteractionElement } from "../interactions/interaction-element.js";
import type { InteractionComponent } from "../interactions/renderer.js";
import { textNameOf } from "../interactions/text-alternative.js";
import { LoadedWords } from "../locales/loaded-words.js";
import type { ProvatiaItem } from "./item.js";

/** The component of an interaction, which names a formula if it is built in. */
type Component = InteractionComponent &
  Partial<Pick<InteractionElement, "nameOf">>;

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
 * The option that `value` chooses in the choice interaction that `component`
 * shows, by its text, or by its place where it has none, as a picture without
 * an alternative; undefined where it chooses none.
 */
function optionOf(
  { interaction, nameOf }: Component,
  value: QtiValue,
): string | number | undefined {
  const options = [...interaction.querySelectorAll("qti-simple-choice")];
  const place = options.findIndex(
    (option) =>
      option.getAttribute("identifier") === valuesOf(value, "identifier")[0],
  );
  const option = options[place];
  return (
    option &&
    (textNameOf(option, { nameOf, writing: ON_ONE_LINE }) || place + 1)
  );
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
      <bdi role="status" tabindex="-1"
        >${answered ? words.final : words.notice}</bdi
      >
      ${
        waiting === undefined || readOnly
          ? nothing
          : html`<button
              class="provatia-button"
              data-variant="primary"
              @click=${() => this.#confirm(waiting)}
            >
              <bdi>${words.confirm(waiting.option)}</bdi>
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
    const component = event.composedPath()[0] as Component;
    const { identifier: response, value } = event;
    const option = value && optionOf(component, value);
    this.#chosen =
      value === undefined || option === undefined
        ? undefined
        : { key: item.itemKey, response, value, option };
    item.requestUpdate();
  }

  /** Gives `chosen` as the final answer. */
  #confirm({ response, value }: Chosen): void {
    this.#chosen = undefined;
    this.#item.dispatchEvent(new ResponseChangedEvent(response, value));
    this.#item.requestUpdate();
  }
}
