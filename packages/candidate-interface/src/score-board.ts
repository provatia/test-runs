/**
 * The page of the score board of an examination
 * (`specs/platform/score-board`), whose identifier its address holds after
 * `#`: its released results by entry number, read again every 10 seconds
 * while the page is shown. A refresh moves no focus and is not announced:
 * the values change in place. What staff wrote, the title and the labels,
 * is in a language nobody stated, which an empty `lang` says.
 */
import "@provatia/tokens/tokens.css";
import "./page/page.css";

import { REQUEST_TIMEOUT_MILLISECONDS } from "@provatia/kernel-client";
import {
  request,
  type ScoreBoard,
  whenShownAfter,
} from "@provatia/platform-client";
import { BUTTON } from "@provatia/tokens/parts/button";
import { FIELD } from "@provatia/tokens/parts/field";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { NOTICE } from "@provatia/tokens/parts/notice";
import { PAGE } from "@provatia/tokens/parts/page";
import { SELECT } from "@provatia/tokens/parts/select";
import { TABLE } from "@provatia/tokens/parts/table";
import { css, html, LitElement, nothing, type TemplateResult } from "lit";

import { BOARD_STRINGS } from "./locales/board.ts";
import type { Language } from "./locales/locale.ts";
import { SCORE_STRINGS } from "./locales/score.ts";
import { LANGUAGE_STYLES } from "./page/language.ts";
import { outcomeLabel, shownValue } from "./page/outcome-value.ts";
import { PageLanguage } from "./page/page-language.ts";

/** How often the board is read while the page is shown. */
const REFRESH_MILLISECONDS = 10_000;

/** What the page shows. */
type Shown =
  | { readonly kind: "reading" }
  /** The board, and whether the last reading of it failed. */
  | {
      readonly kind: "board";
      readonly board: ScoreBoard;
      readonly isUnavailable: boolean;
    }
  /** The board is off, or the address names none. */
  | { readonly kind: "gone" }
  /** No reading has succeeded yet. */
  | { readonly kind: "unavailable" };

/** The score board. */
class ProvatiaScoreBoard extends LitElement {
  static override properties = {
    shown: { state: true },
    page: { state: true },
  };

  static override styles = [
    PAGE,
    FOCUS,
    BUTTON,
    NOTICE,
    TABLE,
    FIELD,
    SELECT,
    LANGUAGE_STYLES,
    css`
      :host {
        display: block;
      }
      .page {
        box-sizing: border-box;
        /* As wide as its table, where the window is: no score is hidden
           beside room for it. */
        width: fit-content;
        min-width: min(
          100%,
          var(--provatia-semantic-size-page) * 2 + 2 *
            var(--provatia-semantic-space-inset-region)
        );
        max-width: 100%;
        margin-inline: auto;
        padding-inline: var(--provatia-semantic-space-inset-region);
      }
      main {
        display: grid;
        justify-items: start;
        gap: var(--provatia-semantic-space-gap-large);
        padding-block: var(--provatia-semantic-space-gap-section);
      }
      header {
        display: grid;
        gap: var(--provatia-semantic-space-gap-small);
      }
      h1 {
        overflow-wrap: anywhere;
      }
      .beside,
      .of {
        color: var(--provatia-semantic-color-text-muted);
      }
      .provatia-table-region {
        max-width: 100%;
      }
      .provatia-table td {
        text-align: end;
      }
      nav ul {
        display: flex;
        flex-wrap: wrap;
        gap: var(--provatia-semantic-space-gap-small);
        margin: 0;
        padding: 0;
        list-style-type: none;
      }
    `,
  ];

  declare shown: Shown;
  declare page: number;

  /** The language of the page. */
  readonly #language = new PageLanguage(
    (language) => BOARD_STRINGS[language].title,
    () => this.requestUpdate(),
  );

  /** Calls off the next reading, or the one under way. */
  #callOff: () => void;

  constructor() {
    super();
    this.shown = { kind: "reading" };
    this.page = 1;
    this.#callOff = () => undefined;
  }

  override connectedCallback(): void {
    super.connectedCallback();
    this.#read();
    addEventListener("hashchange", this.#onAddress);
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    removeEventListener("hashchange", this.#onAddress);
    this.#callOff();
  }

  override render(): TemplateResult {
    const { shown } = this;
    if (shown.kind === "reading") {
      // What stands in the element, for a page that does not open.
      return html`<slot></slot>`;
    }
    return html`<div class="page">
      ${this.#language.choice()}
      <main>${this.#content(shown, this.#language.shown)}</main>
    </div>`;
  }

  /** What the page says of `shown`. */
  #content(
    shown: Exclude<Shown, { readonly kind: "reading" }>,
    language: Language,
  ): TemplateResult {
    const words = BOARD_STRINGS[language];
    if (shown.kind === "gone") {
      return html`<h1>${words.gone.title}</h1>
        <p>${words.gone.explanation}</p>`;
    }
    if (shown.kind === "unavailable") {
      return html`<h1>${words.title}</h1>
        <p class="provatia-notice" data-tone="error">${words.unavailable}</p>`;
    }
    const { board, isUnavailable } = shown;
    return html`<header>
        <p class="beside">${words.title}</p>
        <h1 id="title" lang="">${board.title}</h1>
        <p>${words.explanation}</p>
      </header>
      ${board.closed ? html`<p class="provatia-notice">${words.closed}</p>` : nothing}
      ${
        isUnavailable
          ? html`<p class="provatia-notice" data-tone="error">
              ${words.unavailable}
            </p>`
          : nothing
      }
      ${
        board.awaiting_marking === 0
          ? nothing
          : html`<p>
              ${words.awaitingMarks(
                new Intl.NumberFormat(language).format(board.awaiting_marking),
              )}
            </p>`
      }
      ${
        board.rows.length === 0
          ? html`<p>${words.empty}</p>`
          : this.#table(board, language)
      }
      ${this.#pages(board, language)}`;
  }

  /** Reads the page of the board shown, and again while the page is shown. */
  #read(): void {
    this.#callOff();
    const reading = new AbortController();
    let next = (): void => undefined;
    this.#callOff = () => {
      reading.abort();
      next();
    };
    const examination = encodeURIComponent(location.hash.slice(1));
    void request<ScoreBoard>(
      "GET",
      `/v1/score-boards/${examination}?page=${String(this.page)}`,
      {
        signal: reading.signal,
        timeoutMilliseconds: REQUEST_TIMEOUT_MILLISECONDS,
      },
    ).then((read) => {
      if (reading.signal.aborted) {
        return;
      }
      if (read.ok) {
        this.shown = { kind: "board", board: read.value, isUnavailable: false };
      } else if (read.status === 404 || read.status === 400) {
        // A board turned off shows no value it showed.
        this.shown = { kind: "gone" };
        return;
      } else {
        this.shown =
          this.shown.kind === "board"
            ? { ...this.shown, isUnavailable: true }
            : { kind: "unavailable" };
      }
      next = whenShownAfter(REFRESH_MILLISECONDS, () => this.#read());
    });
  }

  /**
   * Shows the board of an address changed in the tab, such as one typed wrong,
   * for which the browser does not load the page again.
   */
  readonly #onAddress = (): void => {
    this.shown = { kind: "reading" };
    this.#turnTo(1);
  };

  /** Shows the page `page` of the board. */
  #turnTo(page: number): void {
    this.page = page;
    this.#read();
  }

  /** The board's rows, a value under the label of its outcome. */
  #table(board: ScoreBoard, language: Language): TemplateResult {
    const number = new Intl.NumberFormat(language);
    const words = SCORE_STRINGS[language];
    return html`<div
      class="provatia-table-region"
      role="region"
      aria-labelledby="title"
      tabindex="0"
    >
      <table class="provatia-table">
        <thead>
          <tr>
            <th scope="col">${BOARD_STRINGS[language].number}</th>
            ${board.outcomes.map(
              (outcome) =>
                html`<th scope="col">
                  ${outcomeLabel(outcome, words)}
                  ${
                    outcome.maximum == null
                      ? nothing
                      : html`<span class="of"
                          >${words.of(number.format(outcome.maximum))}</span
                        >`
                  }
                </th>`,
            )}
          </tr>
        </thead>
        <tbody>
          ${board.rows.map(
            (row) =>
              html`<tr>
                <th scope="row">${String(row.number)}</th>
                ${row.values.map(
                  (value) =>
                    html`<td>
                      ${value === null ? "–" : shownValue(value, language)}
                    </td>`,
                )}
              </tr>`,
          )}
        </tbody>
      </table>
    </div>`;
  }

  /** A control to each other page, where there are several. */
  #pages(
    board: ScoreBoard,
    language: Language,
  ): TemplateResult | typeof nothing {
    const words = BOARD_STRINGS[language];
    if (board.pages < 2) {
      return nothing;
    }
    const pages = Array.from({ length: board.pages }, (_, index) => index + 1);
    return html`<nav aria-label=${words.pages}>
      <ul>
        ${pages.map(
          (page) =>
            html`<li>
              <button
                class="provatia-button"
                aria-label=${words.page(String(page))}
                aria-current=${page === board.page ? "page" : nothing}
                data-variant=${page === board.page ? "primary" : nothing}
                @click=${() => this.#turnTo(page)}
              >
                ${String(page)}
              </button>
            </li>`,
        )}
      </ul>
    </nav>`;
  }
}

customElements.define("provatia-score-board", ProvatiaScoreBoard);
