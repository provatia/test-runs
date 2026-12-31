import type { AvailableMoves, ItemKey } from "@provatia/kernel-client";
import { BUTTON } from "@provatia/tokens/parts/button";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { ignoreSecondPress } from "@provatia/tokens/presses";
import { css, html, nothing, type PropertyValues } from "lit";

import { EndTestEvent, NavigateEvent } from "../events.js";
import type { LaterStrings } from "../locales/locale.js";
import { PAGE_HEADING_STYLES } from "./page-heading-styles.js";
import { TEXT_STYLES } from "./text-styles.js";
import { LaterElement } from "./later-element.js";
import { type ItemQuestions, nameOf, questionsOf } from "./questions.js";

/**
 * A question to go back to, or an item of several, with its numbers in the
 * test, and why.
 */
interface OpenQuestion extends ItemQuestions {
  /** How many of its questions are not answered. */
  readonly left: number;
  readonly isFlagged: boolean;
}

/**
 * The page that comes before the end of the test, or of a test part that
 * another follows: the questions that are unanswered or flagged, each with a
 * control that opens it, or that more follow in a part that has no list of
 * them; what the end changes; the control that ends; and the way back to the
 * question that was on screen. It is the confirmation that WCAG 2.2 success
 * criterion 3.3.4 asks of a page that submits a test. In a part navigated in
 * linear mode it also comes before the next question where the one on screen is
 * not answered.
 *
 * Where the end waits for every answer and a question listed is not answered,
 * it offers no control that ends, and says that the end comes once each is
 * answered, or with the time. So it does while a stage of an adaptive section
 * may still come, to which it leads on instead. Where another part follows, the
 * end of the part and that of the test each have the page to themselves, with a
 * control that leads to the other: what ends more than the candidate asked for
 * is never one press away.
 *
 * A control dispatches a `NavigateEvent`, which for the way back names the
 * item on screen, or an `EndTestEvent`, and the host does what it asks. The
 * host moves the focus to the page with {@link ProvatiaAnswerCheck.focus}.
 *
 * @example
 * ```ts
 * import { loadLocale } from "@provatia/player-components";
 * import type { AvailableMoves, ItemKey } from "@provatia/player-components";
 *
 * declare const moves: AvailableMoves;
 *
 * const check = document.createElement("provatia-answer-check");
 * check.locale = await loadLocale(["en"]);
 * check.moves = moves;
 * check.position = "I3" as ItemKey;
 * check.answered = ["I1", "I3"] as ItemKey[];
 * document.body.append(check);
 * check.focus();
 * ```
 */
export class ProvatiaAnswerCheck extends LaterElement {
  static override properties = {
    asked: { attribute: false },
    moves: { attribute: false },
    answered: { attribute: false },
    questions: { attribute: false },
    endWaits: { type: Boolean },
    endsWithTime: { type: Boolean },
    questionsFollow: { type: Boolean },
    unanswered: { type: Boolean },
    flagged: { attribute: false },
    position: { attribute: false },
    busy: { type: Boolean },
  };

  static override styles = [
    TEXT_STYLES,
    PAGE_HEADING_STYLES,
    FOCUS,
    BUTTON,
    css`
      :host {
        color: var(--provatia-semantic-color-text-default);
        font-size: var(--provatia-semantic-font-size-body);
        font-variant-numeric: tabular-nums;
      }
      [part="check"] {
        display: grid;
        grid-template-columns: minmax(0, 1fr);
        gap: var(--provatia-semantic-space-gap-large);
        max-width: var(--provatia-semantic-size-page);
        margin-inline: auto;
      }
      h2 {
        text-wrap: balance;
      }
      ul {
        margin: 0;
        padding: 0;
        list-style: none;
      }
      li {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: var(--provatia-semantic-space-gap-small);
        padding-block: var(--provatia-semantic-space-gap-small);
        border-block-start: var(--provatia-semantic-size-border-default) solid
          var(--provatia-semantic-color-border-subtle);
      }
      /* The control stands below where no room is left beside the longest word,
         which goes on in the next line where it is wider than the page. */
      li > span {
        flex: auto;
        width: min-content;
        min-width: 0;
        overflow-wrap: break-word;
      }
      .state {
        color: var(--provatia-semantic-color-text-muted);
      }
      .actions {
        display: flex;
        flex-wrap: wrap;
        gap: var(--provatia-semantic-space-gap-small);
      }
      .actions [data-variant="text"] {
        margin-inline: 0;
      }
    `,
  ];

  /** What the candidate asked for: the end, or the next question. */
  declare asked: "end" | "move";

  /** The moves the kernel reports as available. */
  declare moves: AvailableMoves | undefined;

  /** The keys of the items that are answered. */
  declare answered: readonly ItemKey[];

  /**
   * The questions of the items that stand for several, by key: how many there
   * are, and how many of them are answered.
   */
  declare questions: AvailableMoves["questions"];

  /**
   * Whether the end of the test, or of a test part, waits until every
   * question is answered, as the kernel says with the item.
   */
  declare endWaits: boolean;

  /** Whether a time limit ends the attempt, answered or not. */
  declare endsWithTime: boolean;

  /**
   * Whether questions may follow in the test part that the moves do not hold,
   * as while an adaptive section may present another stage.
   */
  declare questionsFollow: boolean;

  /** Whether the item that was on screen can be answered, and is not. */
  declare unanswered: boolean;

  /** The keys of the items the candidate flagged. */
  declare flagged: readonly ItemKey[];

  /** The key of the item that was on screen. */
  declare position: ItemKey | undefined;

  /** Whether nothing can be asked for now, as while the attempt ends. */
  declare busy: boolean;

  /**
   * Whether the candidate turned from the end the page came with, of the test
   * part or of the test, to the other.
   */
  #isTurned = false;

  constructor() {
    super();
    this.asked = "end";
    this.moves = undefined;
    this.answered = [];
    this.questions = undefined;
    this.endWaits = false;
    this.endsWithTime = false;
    this.questionsFollow = false;
    this.unanswered = false;
    this.flagged = [];
    this.position = undefined;
    this.busy = false;
  }

  /** Moves the focus to the heading, which a screen reader then reads. */
  override focus(options?: FocusOptions): void {
    this.renderRoot.querySelector("h2")?.focus(options);
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    if (changed.has("position") || changed.has("asked")) {
      this.#isTurned = false;
    }
  }

  /** Dispatches `event`, the candidate's request, unless the host is busy. */
  #ask(event: Event): void {
    if (!this.busy) {
      this.dispatchEvent(event);
      ignoreSecondPress();
      if (event instanceof NavigateEvent) {
        this.#isTurned = false;
        this.requestUpdate();
      }
    }
  }

  /** Shows the page of the other end, with the focus at its heading. */
  #turn(): void {
    if (!this.busy) {
      this.#isTurned = !this.#isTurned;
      this.requestUpdate();
      // An update rejects only where rendering throws, which the browser then
      // reports.
      void this.updateComplete.then(() => {
        this.focus();
      });
    }
  }

  /**
   * The questions to go back to, by item and by number: an item that holds
   * no interaction, or stands for no question, asks for no answer, so it is
   * open only once flagged.
   */
  #open({
    items,
    first_number: first = 1,
    without_interaction: withoutInteraction,
    titles,
  }: AvailableMoves): OpenQuestion[] {
    return questionsOf(items, first, this.answered, this.questions, titles)
      .map((questions) => ({
        ...questions,
        left: withoutInteraction.includes(questions.item)
          ? 0
          : questions.count - questions.answered,
        isFlagged: this.flagged.includes(questions.item),
      }))
      .filter(({ left, isFlagged }) => left > 0 || isFlagged);
  }

  /**
   * The heading, over the questions `open`, which are listed; `isEarly` where
   * questions follow that the end leaves out and the list does not hold.
   */
  #heading(
    strings: LaterStrings["check"],
    moves: AvailableMoves,
    open: readonly OpenQuestion[],
    isEarly: boolean,
  ): string {
    if (isEarly) {
      return strings.early;
    }
    if (moves.items.length > 0) {
      return open.length > 0
        ? strings.open(
            open.reduce((sum, { left }) => sum + left, 0),
            open.filter(({ isFlagged }) => isFlagged).length,
          )
        : strings.complete;
    }
    return this.unanswered ? strings.lastUnanswered : strings.last;
  }

  protected override render() {
    const { moves, position, localeShown: locale } = this;
    if (moves === undefined || position === undefined || locale === undefined) {
      return nothing;
    }
    const { language } = locale;
    const {
      later: { check },
      navigation,
      notices,
      progress,
    } = locale.strings;
    const isBusy = this.busy ? "true" : nothing;
    const isLinear = moves.items.length === 0;
    // In a linear part the way on is beside the question, and the end of the
    // test is what the candidate asked for.
    const endsPart = moves.end_test_part && isLinear === this.#isTurned;
    const isEarly =
      this.asked === "end" &&
      (isLinear ? !moves.next_ends_test : moves.end_test_part && !endsPart);
    const listed = this.#open(moves);
    const awaited = listed.filter(
      ({ item, answered, left }) =>
        left > 0 && answered === 0 && !moves.closed_unanswered.includes(item),
    );
    // The kernel refuses the end while a question listed can be answered and
    // is not, or, in a linear part, which lists none, the one on screen.
    const waits =
      this.asked === "end" &&
      this.endWaits &&
      (isLinear ? this.unanswered : awaited.length > 0);
    // While the end waits, the page asks only for what the candidate can do.
    const open = waits
      ? listed.filter(
          (question) => question.isFlagged || awaited.includes(question),
        )
      : listed;
    // A stage still to come is asked for by a move to the next item: from here,
    // or from an item before this one. An end that waits for every answer waits
    // for those of the stage too.
    const mayFollow =
      this.asked === "end" &&
      this.questionsFollow &&
      !isLinear &&
      !isEarly &&
      !waits;
    const isHeld = mayFollow && this.endWaits;
    const way =
      mayFollow && !moves.next ? `${check.earlier(navigation.next)} ` : "";
    const action = (
      part: string,
      text: string,
      act: () => void,
      variant?: "primary" | "text",
    ) =>
      html`<button
        part=${part}
        class="provatia-button"
        data-variant=${variant ?? nothing}
        aria-disabled=${isBusy}
        @click=${act}
      >
        ${text}
      </button>`;
    const turn = () => this.#turn();
    const whenItEnds = this.endsWithTime ? check.waitsOrTime : check.waits;
    const [text, leading] =
      this.asked === "move"
        ? [
            notices.noReturn,
            action(
              "go-on",
              check.goOn,
              () => this.#ask(new NavigateEvent({ move: "next" })),
              "primary",
            ),
          ]
        : waits
          ? [whenItEnds, nothing]
          : isHeld
            ? [
                whenItEnds,
                moves.next
                  ? action(
                      "go-on",
                      navigation.next,
                      () => this.#ask(new NavigateEvent({ move: "next" })),
                      "primary",
                    )
                  : nothing,
              ]
            : endsPart
              ? [
                  check.finalPart,
                  action(
                    "end-test-part",
                    navigation.endTestPart,
                    () =>
                      this.#ask(new NavigateEvent({ move: "end_test_part" })),
                    "primary",
                  ),
                ]
              : [
                  isEarly || mayFollow ? check.finalEarly : check.final,
                  // Also while the kernel holds the end back for a minimum
                  // time, which only its refusal states.
                  action(
                    "end-test",
                    navigation.endTest,
                    () => this.#ask(new EndTestEvent()),
                    "primary",
                  ),
                ];
    const other =
      this.asked === "move" || !moves.end_test_part || waits
        ? nothing
        : !endsPart
          ? action("to-end-test-part", navigation.endTestPart, turn, "text")
          : moves.end_test
            ? action("to-end-test", navigation.endTest, turn, "text")
            : nothing;
    return html`<div part="check" lang=${language}>
      <h2 tabindex="-1">
        <bdi
          >${mayFollow ? check.mayFollow : this.#heading(check, moves, open, isEarly)}</bdi
        >
      </h2>
      ${
        open.length === 0
          ? nothing
          : html`<ul>
              ${open.map((question) => {
                const { item, count, answered, left, isFlagged } = question;
                return html`<li>
                  <span id="question-${item}"
                    >${nameOf(question, progress)}
                    <span class="state"
                      >${[
                        ...(left === 0
                          ? []
                          : answered > 0
                            ? [progress.answered(answered, count)]
                            : [progress.states.unanswered]),
                        ...(isFlagged ? [progress.states.flagged] : []),
                      ].join(", ")}</span
                    ></span
                  >
                  <button
                    class="provatia-button"
                    id="open-${item}"
                    data-item=${item}
                    aria-labelledby="open-${item} question-${item}"
                    aria-disabled=${isBusy}
                    @click=${() => {
                      this.#ask(new NavigateEvent({ move: "item", item }));
                    }}
                  >
                    ${check.openQuestion}
                  </button>
                </li>`;
              })}
            </ul>`
      }
      <p>
        <bdi>${way}${text}</bdi>
      </p>
      <div class="actions">
        ${leading}
        ${action("back", isLinear ? check.backToLast : check.back, () => {
          this.#ask(new NavigateEvent({ move: "item", item: position }));
        })}
        ${other}
      </div>
    </div>`;
  }
}

customElements.define("provatia-answer-check", ProvatiaAnswerCheck);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-answer-check": ProvatiaAnswerCheck;
  }
}
