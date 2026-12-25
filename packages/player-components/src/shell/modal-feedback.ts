import { asError } from "@provatia/attempt-controller";
import type { CatalogCard } from "@provatia/kernel-client";
import { BUTTON } from "@provatia/tokens/parts/button";
import { DIALOG } from "@provatia/tokens/parts/dialog";
import { FLOATING } from "@provatia/tokens/parts/floating";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { moveFocus } from "@provatia/tokens/presses";
import { css, html, nothing, type PropertyValues } from "lit";

import {
  type ActiveSupports,
  NO_SUPPORTS,
} from "../accessibility/active-supports.js";
import { AppliedPresentation } from "../accessibility/applied-presentation.js";
import { DocumentCards } from "../accessibility/card-documents.js";
import { declaredLanguage } from "../accessibility/languages.js";
import { ReadAloudControl } from "../accessibility/read-aloud-control.js";
import {
  contentChange,
  isContentChanged,
  renewAssets,
} from "../content/content-changes.js";
import { qtiElement } from "../content/content-document.js";
import { defaultRegistry } from "../item/default-registry.js";
import { RenderingFailedEvent } from "../events.js";
import { contentPart } from "../content/content-part.js";
import { copyLanguage } from "../content/html-subset.js";
import type { Registry } from "../content/registry.js";
import { LaterElement } from "./later-element.js";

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
 * `later.feedback.label`, which is its title where the first feedback has
 * none, and described by a feedback of one paragraph. The dialog opens, with
 * the focus on the title, once for each markup that holds modal feedback, and
 * for each submission the host counts, so that the same markup given again, as
 * with a later response, does not open it after the candidate closed it with
 * its button, the part `feedback-close`. The catalog cards of the item that
 * the candidate's PNP document selects are presented at the elements of the
 * feedback that refer to their catalogs while the supports turn their supports
 * on, and the feedback takes the presentation the supports ask for; while they
 * turn read-aloud on, a button, the part `read-aloud`, reads it. The item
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
export class ProvatiaModalFeedback extends LaterElement {
  static override properties = {
    markup: { attribute: false },
    catalogCards: { attribute: false, hasChanged: isContentChanged },
    supports: { attribute: false },
    base: { attribute: false },
    registry: { attribute: false },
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
      [part="read-aloud"] {
        align-self: start;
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
   * The catalog cards of the item view, as it gives them, of which those of
   * the item are presented; none unless the host gives them.
   */
  declare catalogCards: readonly CatalogCard[];

  /**
   * The supports turned on for the candidate, with the parameters the PNP
   * document gives them; none unless the host gives them.
   */
  declare supports: ActiveSupports;

  /**
   * The kernel's base URL, against which the path-absolute asset URLs of
   * the feedback resolve.
   */
  declare base: string | undefined;

  /** The renderers of the feedback's content. */
  declare registry: Registry;

  /**
   * How often the candidate has submitted the item, where the host counts it:
   * each time, the feedback opens anew, though its markup is the same.
   */
  declare submissions: number;

  /**
   * The sections of the item's modal feedback, in the element that holds
   * them, and their roots; none for an item without modal feedback.
   */
  #feedback:
    | {
        readonly sections: HTMLElement;
        readonly roots: readonly ShadowRoot[];
        /** The title of the first, where it has one. */
        readonly heading: HTMLElement | undefined;
        /** Whether they say one paragraph, which describes the dialog. */
        readonly isParagraph: boolean;
        readonly styled: Promise<unknown>;
      }
    | undefined;
  readonly #readAloud = new ReadAloudControl(
    this,
    () => this.#feedback?.roots ?? [],
  );
  /** The catalog cards of the feedback. */
  #cards: DocumentCards | undefined;
  /** The feedback and supports whose presentation was last applied. */
  #presented:
    | {
        readonly roots: readonly ShadowRoot[];
        readonly supports: ActiveSupports;
      }
    | undefined;
  /** The presentation applied to the dialog and its content. */
  readonly #presentation = new AppliedPresentation(this);
  /** Settles once the presentation last asked for is applied. */
  #presenting: Promise<void> = Promise.resolve();
  /**
   * The markup the dialog has been opened for, which the feedback rendered
   * again for another locale or registry keeps.
   */
  #openedFor: string | undefined;
  /** The submissions counted as the dialog was last opened. */
  #openedAt = 0;
  /** The language of the item, where it declares one. */
  #language: string | undefined;

  constructor() {
    super();
    this.markup = undefined;
    this.catalogCards = [];
    this.supports = NO_SUPPORTS;
    this.base = undefined;
    this.registry = defaultRegistry;
    this.submissions = 0;
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    const change = contentChange(this, changed, ["markup", "catalogCards"]);
    if (change === undefined) {
      return;
    }
    if (change === "renewed") {
      // The dialog the candidate has closed does not open again.
      this.#openedFor = this.markup;
      for (const root of this.#feedback?.roots ?? []) {
        renewAssets(root, [this.markup, this.catalogCards]);
      }
      return;
    }
    this.#readAloud.stop();
    this.#feedback = undefined;
    this.#cards = undefined;
    if (this.markup === undefined || this.base === undefined) {
      return;
    }
    try {
      const setting = {
        registry: this.registry,
        base: new URL(this.base),
        locale: this.locale,
        unloaded: (error: unknown) =>
          this.dispatchEvent(new RenderingFailedEvent(asError(error))),
      };
      const item = qtiElement(this.markup, "qti-assessment-item", "the markup");
      const feedback = [...item.children].filter(
        (child) => child.localName === "qti-modal-feedback",
      );
      if (feedback.length > 0) {
        const sections = feedback.map((shown) =>
          contentPart(
            document.createElement("div"),
            [shown],
            [item, shown],
            setting,
          ),
        );
        const host = document.createElement("div");
        host.className = "sections";
        host.id = "sections";
        host.append(...sections.map((section) => section.host));
        copyLanguage(item, host);
        this.#language = declaredLanguage(item);
        const roots = sections.map(({ root }) => root);
        const section = roots[0]?.querySelector("section");
        const heading = feedback[0]?.hasAttribute("title")
          ? (section?.querySelector("h2") ?? undefined)
          : undefined;
        this.#feedback = {
          sections: host,
          roots,
          heading,
          isParagraph:
            feedback.length === 1 &&
            isOneParagraph(
              [...(section?.childNodes ?? [])].filter(
                (node) => node !== heading,
              ),
            ),
          styled: Promise.all(sections.map(({ styled }) => styled)),
        };
        this.#cards = new DocumentCards(
          this,
          roots.map((root) => [root, { kind: "item" }]),
          () => this.#feedback?.roots === roots,
        );
      }
    } catch (error) {
      this.dispatchEvent(new RenderingFailedEvent(asError(error)));
    }
  }

  /**
   * Resolves once the feedback is rendered, its stylesheets have loaded or
   * failed to, its catalog cards are presented, and the presentation the supports ask for is applied.
   */
  protected override async getUpdateComplete(): Promise<boolean> {
    const complete = await super.getUpdateComplete();
    await this.#feedback?.styled;
    await this.#cards?.shown;
    await this.#presenting;
    return complete;
  }

  /**
   * Opens the dialog once for each markup and submission, so that an update
   * that keeps both does not open it again after the candidate closed it;
   * applies the
   * presentation the supports ask for, and shows each catalog card while
   * the supports turn its support on.
   */
  protected override updated(): void {
    const feedback = this.#feedback;
    if (feedback === undefined) {
      this.#openedFor = undefined;
      return;
    }
    const dialog = this.renderRoot.querySelector("dialog");
    if (dialog === null || !this.isConnected) {
      // It opens once its words have loaded, unless the item has left.
      return;
    }
    if (
      this.#openedFor !== this.markup ||
      this.#openedAt !== this.submissions
    ) {
      this.#openedFor = this.markup;
      this.#openedAt = this.submissions;
      if (!dialog.open) {
        dialog.showModal();
        // A control below a long feedback would take the focus out of sight.
        const heading = feedback.heading ?? dialog.querySelector("h2");
        if (heading !== null) {
          heading.tabIndex = -1;
          heading.focus();
        }
        dialog.scrollTop = 0;
      }
    }
    const { supports } = this;
    if (
      this.#presented?.roots !== feedback.roots ||
      this.#presented.supports !== supports
    ) {
      const presented = { roots: feedback.roots, supports };
      this.#presented = presented;
      this.#presenting = this.#applyPresentation(presented);
    }
    this.#cards?.show(supports);
  }

  /** Applies the presentation that the supports of `presented` ask for. */
  async #applyPresentation({
    roots,
    supports,
  }: {
    readonly roots: readonly ShadowRoot[];
    readonly supports: ActiveSupports;
  }): Promise<void> {
    try {
      await this.#presentation.apply(supports, roots, this.#language);
    } catch (error) {
      this.dispatchEvent(new RenderingFailedEvent(asError(error)));
    }
  }

  protected override render() {
    if (this.#feedback === undefined) {
      return nothing;
    }
    const locale = this.localeShown;
    if (locale === undefined) {
      return nothing;
    }
    const { language, strings } = locale;
    const { label, close } = strings.later.feedback;
    return html`<dialog
      part="feedback"
      class="provatia-floating provatia-dialog"
      aria-labelledby="feedback-label"
      aria-describedby=${this.#feedback.isParagraph ? "sections" : nothing}
      @close=${() => this.#readAloud.stop()}
    >
      <h2
        id="feedback-label"
        class="provatia-dialog-title"
        lang=${language}
        ?hidden=${this.#feedback.heading !== undefined}
      >
        ${label}
      </h2>
      ${this.#readAloud.button(strings.readAloud.startFeedback)}
      ${this.#feedback.sections}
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
