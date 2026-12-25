/**
 * The confirmation of a final answer: in an item whose first option chosen
 * is its final answer, as the kernel's item view says, an option the
 * candidate chooses is given only once they confirm it by a control that
 * names it, as WCAG 2.2 success criterion 3.3.4 asks of a response that
 * cannot be changed; then the item shows the option chosen and no other
 * that can be (`specs/player/shell` "Answer final once chosen"). It loads
 * with the first such item.
 */
import type { ItemKey, QtiValue } from "@provatia/kernel-client";
import { html, nothing } from "lit";

import { ResponseChangedEvent } from "../events.js";
import type { ProvatiaItem } from "./item.js";
import type { FinalAnswerStrings, Locale } from "../locales/locale.js";
import { shippedWords } from "../locales/selection.js";

/** The words of the confirmation of `locale`, loaded once asked for. */
function wordsOf(locale: Locale): Promise<FinalAnswerStrings> {
  return shippedWords(locale, "finalAnswer", {
    en: async () =>
      (await import("../locales/final-answer-english.js")).ENGLISH_FINAL_ANSWER,
    id: async () =>
      (await import("../locales/final-answer-indonesian.js"))
        .INDONESIAN_FINAL_ANSWER,
  });
}

/**
 * The text of the option `identifier` of the choice interaction
 * `component`, or the identifier where it shows none.
 */
function textOf(component: Element, identifier: string): string {
  const slot = component.shadowRoot
    ?.querySelector(`[data-choice-identifier="${CSS.escape(identifier)}"]`)
    ?.closest("label")
    ?.querySelector("slot");
  const text = (slot?.assignedNodes({ flatten: true }) ?? [])
    .map((node) => node.textContent)
    .join("")
    .trim();
  return text === "" ? identifier : text;
}

/** The identifier a response of one choice names, if it names one. */
function identifierOf(value: QtiValue): string | undefined {
  const identifier = (value as { base?: { identifier?: unknown } | null }).base
    ?.identifier;
  return typeof identifier === "string" ? identifier : undefined;
}

/**
 * Holds the response the candidate chooses in `item` until they confirm
 * it, and makes it final then.
 */
export class FinalAnswer {
  readonly #item: ProvatiaItem;
  /** The choice waiting for its confirmation, of the item `key`. */
  #pending:
    | {
        key: ItemKey | undefined;
        event: ResponseChangedEvent;
        text: string;
      }
    | undefined;
  #words: FinalAnswerStrings | undefined;

  private constructor(item: ProvatiaItem) {
    this.#item = item;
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

  /** The confirmation of `item`, once the words of its locale have loaded. */
  static async of(item: ProvatiaItem): Promise<FinalAnswer> {
    const confirmation = new FinalAnswer(item);
    confirmation.#words = await wordsOf(item.locale);
    return confirmation;
  }

  /**
   * Whether the item takes no other option: it is answered, also where it
   * stays open for the recording beside it, or closed without an answer.
   */
  get isFinal(): boolean {
    const { finalOnceChosen, status, answered } = this.#item;
    return finalOnceChosen && (status === "closed" || answered);
  }

  /**
   * The choice of the response `identifier` that waits for its
   * confirmation, which the item keeps showing until then.
   */
  waiting(identifier: string): QtiValue | undefined {
    const pending = this.#pending;
    if (
      pending === undefined ||
      pending.key !== this.#item.itemKey ||
      pending.event.identifier !== identifier
    ) {
      return undefined;
    }
    return pending.event.value;
  }

  /**
   * Says at the question that its answer is final once chosen, offers the
   * confirmation of the option chosen, and then says that it is final.
   */
  template() {
    const item = this.#item;
    const words = this.#words;
    if (
      !item.finalOnceChosen ||
      words === undefined ||
      (this.isFinal && !item.answered)
    ) {
      return nothing;
    }
    const pending =
      this.#pending?.key === item.itemKey ? this.#pending : undefined;
    return html`<div
      part="final-answer"
      class="provatia-notice"
      lang=${item.locale.language}
    >
      <span role="status" tabindex="-1"
        >${this.isFinal ? words.final : words.notice}</span
      >
      ${
        pending === undefined || this.isFinal || item.readOnly
          ? nothing
          : html`<button
              class="provatia-button"
              data-variant="primary"
              @click=${() => {
                this.#confirm();
              }}
            >
              ${words.confirm(pending.text)}
            </button>`
      }
    </div>`;
  }

  /**
   * Keeps the choice `event` reports from the host until the candidate
   * confirms it, while the item's answer is not final.
   */
  #hold(event: ResponseChangedEvent): void {
    const item = this.#item;
    if (!item.finalOnceChosen || this.isFinal || event.target === item) {
      return;
    }
    event.stopImmediatePropagation();
    const component = event.composedPath()[0] as Element;
    const chosen = identifierOf(event.value);
    this.#pending =
      chosen === undefined
        ? undefined
        : {
            key: item.itemKey,
            event,
            text: textOf(component, chosen),
          };
    item.requestUpdate();
  }

  /**
   * Gives the choice waiting for its confirmation, as the final answer, and
   * moves the focus from the control, which goes, to the words that say the
   * answer is final, where it would otherwise be lost to the page.
   */
  #confirm(): void {
    const pending = this.#pending;
    const item = this.#item;
    if (pending === undefined || pending.key !== item.itemKey) {
      return;
    }
    this.#pending = undefined;
    item.dispatchEvent(
      new ResponseChangedEvent(
        pending.event.identifier,
        pending.event.value,
        pending.event.state,
      ),
    );
    item.requestUpdate();
    void item.updateComplete.then(() => {
      item.renderRoot
        .querySelector<HTMLElement>('[part="final-answer"] [role="status"]')
        ?.focus();
    });
  }
}
