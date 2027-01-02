import { BUTTON } from "@provatia/tokens/parts/button";
import { DIALOG } from "@provatia/tokens/parts/dialog";
import { FLOATING } from "@provatia/tokens/parts/floating";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { moveFocus } from "@provatia/tokens/presses";
import { css, html, nothing, type PropertyValues } from "lit";

import { declaredLanguage } from "../accessibility/languages.js";
import { contentChange, withoutGrants } from "../content/content-changes.js";
import { childrenNamed, qtiElement } from "../content/content-document.js";
import { coverPage } from "../content/covered-page.js";
import { modalFeedbackParts } from "../item/item-rendering.js";
import { FeedbackElement } from "./feedback-element.js";

/**
 * What a description, which is words alone, does not say as it reads: a
 * formula, also while it loads, a table, a recording, and the cards beside
 * what refers to a catalog.
 */
const NOT_WORDS =
  "math, .provatia-awaited, table, audio, video, [data-catalog-idref]";

/** Whether `content` is one paragraph, and holds nothing of {@link NOT_WORDS}. */
function isOneParagraph(content: readonly Node[]): boolean {
  const [paragraph, ...others] = content.filter(
    (node) => node instanceof Element || node.textContent?.trim() !== "",
  );
  return (
    others.length === 0 &&
    paragraph instanceof Element &&
    paragraph.matches(`p:not(:has(${NOT_WORDS}))`)
  );
}

/**
 * The modal feedback of an item as the kernel presents it, from the item's
 * markup: each `qti-modal-feedback` in a section of its own, with its title,
 * when it has one, as a heading, styled by the item's stylesheets and then by
 * its own, which a shadow root keeps from the dialog's controls, in a modal
 * dialog, the part `feedback`, labelled with the locale's
 * `later.feedback.label`, which is its title where the first feedback has none,
 * and described by a feedback of one paragraph. The dialog opens, with the
 * focus on the title, once for each markup that holds modal feedback, and for
 * each submission the host counts, so that the same markup given again, as with
 * a later response, does not open it after the candidate closed it with its
 * button, the part `feedback-close`, of which a `close` event tells. It holds
 * the catalog cards and takes the presentation that the supports ask for; while
 * they turn read-aloud on, a button, the part `read-aloud`, reads it. The item
 * renderer shows its modal feedback with it, and the complete player in its
 * `dialogs` region. Markup it cannot show, and code of the supports that fails
 * to load, are reported with a `RenderingFailedEvent`, and nothing is shown.
 *
 * @example
 * ```ts
 * import type { ItemView } from "@provatia/kernel-client";
 * import { loadLocale } from "@provatia/player-components";
 *
 * declare const view: ItemView;
 *
 * const feedback = document.createElement("provatia-modal-feedback");
 * feedback.locale = await loadLocale(["en"]);
 * feedback.base = "https://kernel.example";
 * feedback.markup = view.markup;
 * document.body.append(feedback);
 * ```
 */
export class ProvatiaModalFeedback extends FeedbackElement {
  static override properties = {
    markup: { attribute: false },
    submissions: { attribute: false },
  };

  static override styles = [
    FOCUS,
    BUTTON,
    FLOATING,
    DIALOG,
    css`
      [part="feedback"] {
        font-family: var(--provatia-semantic-font-family-body);
        font-size: var(--provatia-semantic-font-size-body);
        line-height: var(--provatia-semantic-font-line-height-body);
      }
      .sections {
        display: flex;
        flex-direction: column;
        gap: var(--provatia-semantic-space-gap-medium);
      }
      /* The dialog is as wide as they are, and a container has no width of its
         own (\`content/later-shared-css.ts\`). */
      .sections > * {
        container-type: normal;
      }
      [part="read-aloud"] {
        align-self: start;
      }
      /* It takes no gap before it says anything. */
      [part="voiceless"]:not(:has(*)) {
        position: absolute;
      }
    `,
  ];

  /**
   * The markup of the item as presented, a `qti-assessment-item` document.
   * Nothing is shown until it and {@link ProvatiaModalFeedback.base} are
   * set.
   */
  declare markup: string | undefined;

  /**
   * How often the candidate has submitted the item, where the host counts it:
   * each time, the feedback opens anew, though its markup is the same.
   */
  declare submissions: number;

  /** The title of the first feedback shown, where it has one. */
  #heading: HTMLElement | undefined;
  /** Whether the feedback says one paragraph, which describes the dialog. */
  #isParagraph = false;
  /**
   * The markup the dialog has been opened for, without the grants of its asset
   * URLs, which the feedback rendered again for another locale or registry
   * keeps.
   */
  #openedFor: string | undefined;
  /** The submissions counted as the dialog was last opened. */
  #openedAt = 0;

  constructor() {
    super();
    this.markup = undefined;
    this.submissions = 0;
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.#cover();
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    const { markup, catalogCards } = this;
    this.follow(
      contentChange(this, changed, ["markup", "catalogCards"]),
      [markup, catalogCards],
      (setting) => {
        if (markup === undefined) {
          return [];
        }
        const item = qtiElement(markup, "qti-assessment-item", "the markup");
        const feedback = childrenNamed(item, "qti-modal-feedback");
        const parts = modalFeedbackParts(item, feedback, setting);
        const section = parts[0]?.root.querySelector("section");
        this.#heading = feedback[0]?.hasAttribute("title")
          ? (section?.querySelector("h2") ?? undefined)
          : undefined;
        this.#isParagraph =
          feedback.length === 1 &&
          isOneParagraph(
            [...(section?.childNodes ?? [])].filter(
              (node) => node !== this.#heading,
            ),
          );
        this.language = declaredLanguage(item);
        return parts;
      },
    );
  }

  protected override updated(changed: PropertyValues<this>): void {
    super.updated(changed);
    this.#open();
    this.#cover();
  }

  /** Has the page beneath the dialog make no sound while that is open. */
  #cover(): void {
    coverPage(
      this,
      this.isConnected &&
        this.renderRoot.querySelector("dialog")?.open === true,
    );
  }

  /**
   * Opens the dialog once for each markup and submission, so that an update
   * that keeps both does not open it again after the candidate closed it.
   */
  #open(): void {
    if (this.parts.length === 0) {
      this.#openedFor = undefined;
      return;
    }
    const dialog = this.renderRoot.querySelector("dialog");
    if (dialog === null || !this.isConnected) {
      // It opens once its words have loaded, unless the item has left.
      return;
    }
    const openedFor = withoutGrants(this.markup ?? "");
    if (this.#openedFor === openedFor && this.#openedAt === this.submissions) {
      return;
    }
    this.#openedFor = openedFor;
    this.#openedAt = this.submissions;
    if (!dialog.open) {
      dialog.showModal();
      // A control below a long feedback would take the focus out of sight.
      const heading = this.#heading ?? dialog.querySelector("h2");
      if (heading !== null) {
        heading.tabIndex = -1;
        heading.focus();
      }
      dialog.scrollTop = 0;
    }
  }

  protected override render() {
    const locale = this.localeShown;
    if (this.parts.length === 0 || locale === undefined) {
      return nothing;
    }
    const { language, strings } = locale;
    const { label, close, readAloud } = strings.later.feedback;
    return html`<dialog
      part="feedback"
      class="provatia-floating provatia-dialog"
      aria-labelledby="feedback-label"
      aria-describedby=${this.#isParagraph ? "sections" : nothing}
      @close=${() => {
        this.readAloud.clear();
        this.#cover();
        // Safari leaves it on the control for a while, though that is hidden,
        // and whoever gives it back would find it taken.
        (this.shadowRoot?.activeElement as HTMLElement | null)?.blur();
        this.dispatchEvent(new Event("close"));
      }}
    >
      <h2
        id="feedback-label"
        class="provatia-dialog-title"
        lang=${language}
        ?hidden=${this.#heading !== undefined}
      >
        ${label}
      </h2>
      ${this.readAloud.button(readAloud)}
      <div id="sections" class="sections">
        ${this.parts.map(({ host }) => host)}
      </div>
      <div class="provatia-dialog-actions">
        <button
          part="feedback-close"
          class="provatia-button"
          data-variant="primary"
          lang=${language}
          @click=${(event: Event) => {
            const button = event.currentTarget as HTMLElement;
            moveFocus(() => button.closest("dialog")?.close());
          }}
        >
          ${close}
        </button>
      </div>
    </dialog>`;
  }
}

customElements.define("provatia-modal-feedback", ProvatiaModalFeedback);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-modal-feedback": ProvatiaModalFeedback;
  }
}
