import type { AttemptReview } from "@provatia/kernel-client";
import { NOTICE } from "@provatia/tokens/parts/notice";
import { css, nothing } from "lit";

import {
  type ActiveSupports,
  NO_SUPPORTS,
} from "../accessibility/active-supports.js";
import type { Registry } from "../content/registry.js";
import { defaultRegistry } from "../item/default-registry.js";
import type { ProvatiaItem } from "../item/item.js";
import { LaterElement } from "./later-element.js";
import type { ProvatiaTestFeedback } from "./test-feedback.js";
import { TEXT_STYLES } from "./text-styles.js";

/**
 * The review of a completed attempt, from what the kernel returns for it: the
 * test feedback shown at its end, and each item the review policy lets the
 * candidate review, under its number and read-only, with the candidate's
 * responses and the inline and modal feedback the kernel shows with them, and,
 * where the kernel returns solutions, the correct ones: written beneath the
 * choices where all of them are of choice interactions, or else, unless the
 * candidate's are correct, in the item shown again with them; the item's
 * `SCORE`, and, last, the feedback blocks the kernel shows, under the heading
 * of its explanation. A question the candidate did not open, or that the review
 * may not show, is named as such, and so is a score that is still awaited, of
 * which a notice tells first. Under a review policy that lets the candidate
 * review no item, it shows the test feedback alone.
 *
 * A portable custom interaction is constructed with the status `review` and
 * the state it last reported, and beside the correct responses with the status
 * `solution`, bound to its correct response. Each item and the test feedback
 * are shown with the supports turned on for the candidate and the catalog cards
 * the kernel returns with them, as during the attempt. What shows the review
 * loads with the first one shown, and its `updateComplete` settles once the
 * review is shown.
 *
 * @example
 * ```ts
 * import { loadLocale } from "@provatia/player-components";
 * import type { AttemptReview } from "@provatia/player-components";
 *
 * declare const review: AttemptReview;
 *
 * const shown = document.createElement("provatia-review");
 * shown.locale = await loadLocale(["en"]);
 * shown.base = "https://kernel.example";
 * shown.review = review;
 * document.body.append(shown);
 * ```
 */
export class ProvatiaReview extends LaterElement {
  static override properties = {
    review: { attribute: false },
    supports: { attribute: false },
    base: { attribute: false },
    registry: { attribute: false },
  };

  static override styles = [
    TEXT_STYLES,
    NOTICE,
    css`
      :host {
        color: var(--provatia-semantic-color-text-default);
        font-size: var(--provatia-semantic-font-size-body);
      }
      [part="review"],
      [part="item"] {
        display: grid;
        grid-template-columns: minmax(0, 1fr);
        gap: var(--provatia-semantic-space-gap-large);
      }
      ol {
        margin: 0;
        padding: 0;
        list-style: none;
      }
      [part="item"] {
        padding-block: var(--provatia-semantic-space-gap-section);
      }
      li:not(:first-child) [part="item"] {
        border-block-start: var(--provatia-semantic-size-border-default) solid
          var(--provatia-semantic-color-border-subtle);
      }
      li:first-child [part="item"] {
        padding-block-start: 0;
      }
      header {
        display: flex;
        flex-wrap: wrap;
        align-items: baseline;
        justify-content: space-between;
        gap: var(--provatia-semantic-space-gap-small)
          var(--provatia-semantic-space-gap-medium);
      }
      h2,
      h3 {
        margin: 0;
      }
      h2,
      h3,
      header p {
        font-size: var(--provatia-semantic-font-size-body);
        font-weight: var(--provatia-semantic-font-weight-strong);
      }
      h3,
      [part="reason"] {
        color: var(--provatia-semantic-color-text-muted);
      }
    `,
  ];

  /** What the kernel returns for the review of the completed attempt. */
  declare review: AttemptReview | undefined;

  /**
   * The supports turned on for the candidate, with the parameters the
   * candidate's PNP document gives them, which the review's items and its
   * test feedback are shown with; none unless the host gives them.
   */
  declare supports: ActiveSupports;

  /**
   * The kernel's base URL, against which the path-absolute asset URLs of
   * the review resolve. Nothing is shown of the items and the feedback
   * until it is set.
   */
  declare base: string | undefined;

  /** The renderers of the items' and the feedback's content. */
  declare registry: Registry;

  /** What shows a review, once its code has loaded. */
  #content: typeof import("./review-content.js") | undefined;
  /** Its loading, settled once it has loaded or failed to. */
  #loading: Promise<void> | undefined;

  constructor() {
    super();
    this.review = undefined;
    this.supports = NO_SUPPORTS;
    this.base = undefined;
    this.registry = defaultRegistry;
  }

  /**
   * Asks again for what of the review failed to load, as a host does once the
   * connection is back: its code, or what its items and its test feedback show.
   */
  loadAgain(): void {
    this.requestUpdate();
    for (const shown of this.renderRoot.querySelectorAll<
      ProvatiaItem | ProvatiaTestFeedback
    >("provatia-item, provatia-test-feedback")) {
      shown.loadAgain();
    }
  }

  /** Settles once the review is shown, its code loaded where it loads. */
  protected override async getUpdateComplete(): Promise<boolean> {
    await super.getUpdateComplete();
    await this.#loading;
    return super.getUpdateComplete();
  }

  protected override willUpdate(): void {
    if (this.review !== undefined && this.#content === undefined) {
      this.#loading ??= import("./review-content.js").then(
        (content) => {
          this.#content = content;
          this.requestUpdate();
        },
        // Nothing is shown until it loads: the next update asks for it again.
        () => {
          this.#loading = undefined;
        },
      );
    }
  }

  protected override render() {
    const { review } = this;
    const locale = review && this.localeShown;
    return review === undefined ||
      locale === undefined ||
      this.#content === undefined
      ? nothing
      : this.#content.reviewContent(this, review, locale);
  }
}

customElements.define("provatia-review", ProvatiaReview);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-review": ProvatiaReview;
  }
}
