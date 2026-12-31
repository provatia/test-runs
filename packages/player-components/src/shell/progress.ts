import { FLAG_CLOTH, FLAG_POLE } from "@provatia/tokens/icons";
import { ICON } from "@provatia/tokens/parts/icon";
import type { AvailableMoves, ItemKey } from "@provatia/kernel-client";
import { BUTTON } from "@provatia/tokens/parts/button";
import { FLOATING } from "@provatia/tokens/parts/floating";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { ignoreSecondPress, moveFocus } from "@provatia/tokens/presses";
import { adoptStyles, css, html, nothing, type PropertyValues } from "lit";

import { FlagItemEvent } from "../events.js";
import { isSame } from "../content/response-values.js";
import { LocalizedElement } from "../localized-element.js";
import type { QuestionNumbers } from "../locales/locale.js";
import { type ItemQuestions, questionsOf } from "./questions.js";
import {
  AGAIN_MILLISECONDS,
  QUICK_MILLISECONDS,
  UNLOADED_MILLISECONDS,
} from "./waits.js";

/**
 * What the host gives anew with each snapshot, as each second of a time
 * limit, and which is drawn again only where it holds something else.
 */
const LISTED = {
  attribute: false,
  hasChanged: (value: unknown, before: unknown) => !isSame(value, before),
};

/** The code of the list. */
type QuestionList = typeof import("./question-list.js");

/**
 * What is told of a list asked for: that it loads, that it did not, or that no
 * answer came for its code.
 */
type Told = "loading" | "unloaded" | "unanswered" | undefined;

/**
 * The number of the question on screen and of the last of its test part, as
 * "2 of 3", or "11 to 20 of 40" for an item of several questions, and as
 * "Question 2" while no last is known. Under it stand how many of the
 * questions the candidate may open are answered and how many are not, and
 * beside it a control that flags the one on screen to come back to it.
 * Pressing the place opens the list of them, each answered or not, with the
 * labels of the choices chosen where the kernel gives them, and flagged or
 * not, in words too. An item that holds no interaction, such as a page of
 * instructions, is counted neither way, and listed as neither; an item of
 * several questions is counted as them, and listed once, with how many of them
 * are answered. Choosing one dispatches a `NavigateEvent`, and the control
 * under them a `CheckAnswersEvent`. The flag dispatches a `FlagItemEvent`. The
 * host does what they ask, and gives `answered` and `flagged` again.
 *
 * The list opens above the progress, or below it where the screen has no room
 * above, and takes the focus, at the question on screen; the arrow keys move
 * it, the Tab key goes on to the control under them, and Escape, a press
 * elsewhere, or leaving the list closes it. Escape at the place takes back that
 * the list was asked for, where it has not opened yet.
 *
 * Where the item on screen is not among the items, as in a test part navigated
 * in linear mode, the numbers are text, and nothing else is shown.
 *
 * @example
 * ```ts
 * import { loadLocale } from "@provatia/player-components";
 * import type { ItemKey } from "@provatia/player-components";
 *
 * const progress = document.createElement("provatia-progress");
 * progress.locale = await loadLocale(["en"]);
 * progress.items = ["I1", "I2", "I3"] as ItemKey[];
 * progress.answered = ["I1"] as ItemKey[];
 * progress.position = "I2" as ItemKey;
 * progress.numbers = { first: 2, last: 2 };
 * progress.lastNumber = 3;
 * progress.addEventListener("provatia-flag-item", (event) => {
 *   progress.flagged = event.isFlagged ? [event.item] : [];
 * });
 * document.body.append(progress);
 * ```
 */
export class ProvatiaProgress extends LocalizedElement {
  static override properties = {
    numbers: LISTED,
    lastNumber: { attribute: false },
    items: LISTED,
    firstNumber: { attribute: false },
    answered: LISTED,
    questions: LISTED,
    titles: LISTED,
    chosenLabels: LISTED,
    withoutInteraction: LISTED,
    flagged: LISTED,
    position: { attribute: false },
    busy: { type: Boolean },
    hasUnstored: { attribute: false },
  };

  static override styles = [
    FOCUS,
    BUTTON,
    // Of the list too, which opens in this element.
    FLOATING,
    ICON,
    css`
      :host {
        display: flex;
        justify-content: center;
        gap: var(--provatia-semantic-space-gap-medium);
        color: var(--provatia-semantic-color-text-default);
        font-family: var(--provatia-semantic-font-family-body);
        font-size: var(--provatia-semantic-font-size-body);
        font-variant-numeric: tabular-nums;
        line-height: var(--provatia-semantic-font-line-height-body);
        text-align: center;
      }
      :is([part="place"], [part="flag"])[data-variant] {
        margin-inline: 0;
        padding-inline: var(--provatia-semantic-space-gap-small);
      }
      /* The count stands under the place, in the small text of what stands
         beside the point. */
      [part="place"] {
        flex-direction: column;
        gap: 0;
      }
      /* Numbers, and a title, which may be of any length, go on in the next
         line where there is little room between the moves. */
      :is(:host, [part="place"]) {
        min-width: 0;
        overflow-wrap: anywhere;
        text-wrap: balance;
      }
      [part="flag"] {
        flex: none;
      }
      [part="tally"] {
        font-weight: var(--provatia-semantic-font-weight-body);
        font-size: var(--provatia-semantic-font-size-small);
      }
      /* Where the list opens; a press goes through to what lies under it. */
      [part="told"] {
        position: absolute;
        z-index: 1;
        inset-block-end: calc(100% + var(--provatia-semantic-space-gap-small));
        inset-inline: 0;
        margin: 0;
        pointer-events: none;
      }
      [part="told"] > span {
        display: inline-block;
        padding: var(--provatia-semantic-space-gap-small)
          var(--provatia-semantic-space-gap-medium);
      }
      .provatia-icon {
        stroke-linejoin: round;
      }
      [part="flag"][aria-pressed="true"] {
        color: var(--provatia-semantic-color-text-default);
      }
      [part="flag"][aria-pressed="true"] .cloth {
        fill: var(--provatia-semantic-color-highlight);
      }
      @media (forced-colors: active) {
        [part="flag"][aria-pressed="true"] .cloth {
          fill: Highlight;
        }
      }
      /* The word beside the flag gives way where there is little room, and the
         space beside the place, whose counts then stand one over the other. */
      @media (width < 40rem) {
        :host {
          gap: 0;
        }
        :is([part="place"], [part="flag"])[data-variant] {
          padding-inline: 0;
        }
        [part="place"] {
          font-size: var(--provatia-semantic-font-size-small);
        }
        .word {
          display: none;
        }
      }
    `,
  ];

  /** The numbers of the question on screen, if any. */
  declare numbers: QuestionNumbers | undefined;

  /** The number of the last question of its test part, where it is known. */
  declare lastNumber: number | undefined;

  /**
   * The items the candidate may move to directly, in the order of their
   * numbers, as the kernel reports them.
   */
  declare items: readonly ItemKey[];

  /** The number of the first question of them, after which the rest count. */
  declare firstNumber: number;

  /** Those of them that are answered. */
  declare answered: readonly ItemKey[];

  /**
   * The questions of those that stand for several, by key: how many there
   * are, and how many of them are answered.
   */
  declare questions: AvailableMoves["questions"];

  /**
   * The titles of those that stand for no question, and of the item on
   * screen where it does, by key.
   */
  declare titles: AvailableMoves["titles"];

  /**
   * The labels of the choices chosen in those answered that have them, by
   * key, as the kernel gives them.
   */
  declare chosenLabels: Readonly<Record<string, readonly string[]>>;

  /** Those of them that hold no interaction, and so ask for no answer. */
  declare withoutInteraction: readonly ItemKey[];

  /** Those of them that the candidate flagged. */
  declare flagged: readonly ItemKey[];

  /** The key of the item on screen, if any. */
  declare position: ItemKey | undefined;

  /**
   * Whether no move can be asked for now, as while one is in progress. The
   * list opens all the same, and its controls ask for nothing.
   */
  declare busy: boolean;

  /**
   * Whether this page alone holds an answer, which would go with it, so that
   * the candidate is not told to reload it.
   */
  declare hasUnstored: boolean;

  /** The list, while it is open. */
  #list: QuestionList | undefined;
  /** The last asking for the list, until it opens or is not wanted. */
  #asking: symbol | undefined;
  #told: Told;

  /** Closes the list, or what is told of it, at a press outside it. */
  readonly #closeOutside: (event: Event) => void;

  constructor() {
    super();
    this.numbers = undefined;
    this.lastNumber = undefined;
    this.items = [];
    this.firstNumber = 1;
    this.answered = [];
    this.questions = undefined;
    this.titles = undefined;
    this.chosenLabels = {};
    this.withoutInteraction = [];
    this.flagged = [];
    this.position = undefined;
    this.busy = false;
    this.hasUnstored = false;
    this.#closeOutside = (event) => {
      if (!event.composedPath().includes(this)) {
        this.#close();
      }
    };
    this.addEventListener("focusout", (event) => {
      const to = event.relatedTarget;
      if (to instanceof Node && !this.contains(to)) {
        this.#close();
      }
    });
    this.addEventListener("keydown", (event) => {
      if (event.key === "Escape" && this.#asking !== undefined) {
        event.stopPropagation();
        this.#leave();
      }
    });
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.#asking = undefined;
    this.#close();
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    if (changed.has("position")) {
      // It was asked for at the question before.
      this.#asking = undefined;
      this.#told = undefined;
    }
    // The navigation around it gives a title a line of its own on a phone.
    this.toggleAttribute("data-titled", this.#title !== undefined);
  }

  /** The title of the item on screen, where it stands for no question. */
  get #title(): string | undefined {
    return this.titles?.[this.position ?? ""];
  }

  /**
   * Opens the list, whose code a player has loaded after its first question.
   * Where it is not there yet, that it loads is told, and it opens once it has.
   * Where no answer comes, the candidate is told to reload the page. Where it
   * does not load, that is told once, and it is asked for again until it opens,
   * or the candidate takes that back or is at another question: that the
   * browser is online does not say that a request arrives.
   */
  async #open(isAgain = false): Promise<void> {
    const asking = Symbol();
    this.#asking = asking;
    const tell = (told: Told) => {
      if (this.#asking === asking && !isAgain) {
        this.#told = told;
        this.requestUpdate();
      }
    };
    tell(undefined);
    const loading = setTimeout(tell, QUICK_MILLISECONDS, "loading");
    const unanswered = setTimeout(tell, UNLOADED_MILLISECONDS, "unanswered");
    let list: QuestionList | undefined;
    try {
      list = await import("./question-list.js");
    } catch {
      tell("unloaded");
    }
    clearTimeout(loading);
    clearTimeout(unanswered);
    if (this.#asking !== asking) {
      return;
    }
    document.addEventListener("pointerdown", this.#closeOutside);
    if (list === undefined) {
      setTimeout(() => {
        if (this.#asking === asking) {
          void this.#open(true);
        }
      }, AGAIN_MILLISECONDS);
      return;
    }
    this.#asking = undefined;
    this.#told = undefined;
    const root = this.renderRoot as ShadowRoot;
    adoptStyles(root, [
      ...ProvatiaProgress.elementStyles,
      ...list.QUESTION_LIST_STYLES,
    ]);
    this.#list = list;
    this.requestUpdate();
    await this.updateComplete;
    const shown = root.querySelector('[part="list"]');
    shown?.toggleAttribute("data-below", shown.getBoundingClientRect().top < 0);
    // A candidate who answers meanwhile keeps the focus where they answer.
    if (
      this.matches(":focus-within") ||
      document.activeElement === document.body
    ) {
      moveFocus(() => {
        root.querySelector<HTMLElement>("[aria-current]")?.focus();
      });
    }
  }

  /** Closes the list, or takes away the words that it did not load. */
  #close(): void {
    this.#list = undefined;
    if (this.#told === "unloaded") {
      this.#told = undefined;
    }
    document.removeEventListener("pointerdown", this.#closeOutside);
    this.requestUpdate();
  }

  /**
   * Closes the list, from which the focus returns to the place, and dispatches
   * `event`, what the candidate chose in it, if anything.
   */
  #leave(event?: Event): void {
    if (event !== undefined && this.busy) {
      return;
    }
    this.#close();
    this.renderRoot.querySelector<HTMLElement>('[part="place"]')?.focus();
    if (event === undefined) {
      this.#asking = undefined;
      this.#told = undefined;
    } else {
      this.dispatchEvent(event);
      // The list stood over the question, on a choice of which it would fall.
      ignoreSecondPress();
    }
  }

  /**
   * How many questions of those `listed` that ask for an answer are answered,
   * and how many are not.
   */
  #tally(listed: readonly ItemQuestions[]): readonly [number, number] {
    let [done, open] = [0, 0];
    for (const { item, answered, count } of listed) {
      if (!this.withoutInteraction.includes(item)) {
        done += answered;
        open += count - answered;
      }
    }
    return [done, open];
  }

  protected override render() {
    const { position, numbers, lastNumber: last } = this;
    if (position === undefined) {
      return nothing;
    }
    const { language } = this.locale;
    const { progress } = this.locale.strings;
    const place =
      this.#title ??
      (numbers === undefined
        ? undefined
        : last === undefined
          ? progress.question(numbers)
          : progress.place(numbers, last));
    if (place === undefined) {
      return nothing;
    }
    const shortPlace =
      numbers === undefined || last === undefined
        ? place
        : progress.shortPlace(numbers, last);
    if (!this.items.includes(position)) {
      return html`<span
        part="numbers"
        dir="auto"
        lang=${language}
        .textContent=${shortPlace}
      ></span>`;
    }
    const listed = questionsOf(
      this.items,
      this.firstNumber,
      this.answered,
      this.questions,
      this.titles,
    );
    const told =
      this.#told === "unanswered" && this.hasUnstored ? "loading" : this.#told;
    const isFlagged = this.flagged.includes(position);
    const counts = this.#tally(listed);
    const tally = progress.tally(...counts);
    // The label of the place says what its text leaves out.
    return html`<p part="told" role="status" lang=${language}>
        ${told === undefined ? nothing : html`<span class="provatia-floating">${progress[told]}</span>`}
      </p>
      <button
        part="place"
        class="provatia-button"
        data-variant="text"
        lang=${language}
        aria-label=${`${place}, ${tally}`}
        aria-expanded=${this.#list === undefined ? "false" : "true"}
        aria-controls=${this.#list === undefined ? nothing : "list"}
        @click=${() => {
          if (this.#list !== undefined) {
            this.#close();
          } else if (told === undefined || told === "unloaded") {
            // It tells what does not load, and never rejects.
            void this.#open();
          }
        }}
      >
        <span dir="auto" .textContent=${shortPlace}></span>
        <span part="tally" dir="auto" .textContent=${tally}></span>
      </button>
      ${
        this.#list?.questionList(this, listed, counts, (event) => {
          this.#leave(event);
        }) ?? nothing
      }
      <button
        part="flag"
        class="provatia-button"
        data-variant="text"
        lang=${language}
        title=${progress.flag}
        aria-label=${progress.flag}
        aria-pressed=${isFlagged ? "true" : "false"}
        @click=${() => {
          this.dispatchEvent(new FlagItemEvent(position, !isFlagged));
          ignoreSecondPress();
        }}
      >
        <svg class="provatia-icon" viewBox="0 0 20 20" aria-hidden="true">
          <path class="cloth" d=${FLAG_CLOTH} />
          <path d=${FLAG_POLE} />
        </svg>
        <span class="word">${progress.flag}</span>
      </button>`;
  }
}

customElements.define("provatia-progress", ProvatiaProgress);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-progress": ProvatiaProgress;
  }
}
