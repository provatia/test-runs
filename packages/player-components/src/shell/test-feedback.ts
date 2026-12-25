import { asError } from "@provatia/attempt-controller";
import type { CatalogCard } from "@provatia/kernel-client";
import { BUTTON } from "@provatia/tokens/parts/button";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { css, html, nothing, type PropertyValues } from "lit";

import {
  type ActiveSupports,
  NO_SUPPORTS,
} from "../accessibility/active-supports.js";
import { AppliedPresentation } from "../accessibility/applied-presentation.js";
import { DocumentCards } from "../accessibility/card-documents.js";
import { ReadAloudControl } from "../accessibility/read-aloud-control.js";
import {
  contentChange,
  isContentChanged,
  renewAssets,
} from "../content/content-changes.js";
import { qtiElement } from "../content/content-document.js";
import { defaultRegistry } from "../item/default-registry.js";
import { RenderingFailedEvent } from "../events.js";
import { type ContentPart, contentPart } from "../content/content-part.js";
import type { Registry } from "../content/registry.js";
import { LaterElement } from "./later-element.js";

/**
 * The test feedback the kernel returns, during the test or at the end of a
 * test part or of the test: each `qti-test-feedback` in a section of its
 * own, with its title, when it has one, as a heading, in a region labelled
 * with the locale's `later.feedback.label`. The catalog cards of the feedback
 * that the candidate's PNP document selects are presented at the elements
 * that refer to their catalogs while the supports turn their supports on,
 * and the feedback takes the presentation they ask for; while they turn
 * read-aloud on, a button, the part `read-aloud`, reads it. The stylesheets a
 * feedback declares style it alone.
 * Markup it cannot show is reported with a `RenderingFailedEvent`, and nothing
 * is shown.
 *
 * @example
 * ```ts
 * import { loadLocale } from "@provatia/player-components";
 *
 * const feedback = document.createElement("provatia-test-feedback");
 * feedback.locale = await loadLocale(["en"]);
 * feedback.base = "https://kernel.example";
 * feedback.feedback = [
 *   '<qti-test-feedback xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" access="atEnd" outcome-identifier="PART_ONE" show-hide="show" identifier="complete"><qti-content-body><p>Part 1 complete</p></qti-content-body></qti-test-feedback>',
 * ];
 * document.body.append(feedback);
 * ```
 */
export class ProvatiaTestFeedback extends LaterElement {
  static override properties = {
    feedback: { attribute: false, hasChanged: isContentChanged },
    catalogCards: { attribute: false, hasChanged: isContentChanged },
    supports: { attribute: false },
    base: { attribute: false },
    registry: { attribute: false },
  };

  static override styles = [
    FOCUS,
    BUTTON,
    css`
      :host {
        display: block;
        color: var(--provatia-semantic-color-text-default);
        font-family: var(--provatia-semantic-font-family-body);
        font-size: var(--provatia-semantic-font-size-body);
        line-height: var(--provatia-semantic-font-line-height-body);
      }
      [part="feedback"] {
        display: flex;
        flex-direction: column;
        gap: var(--provatia-semantic-space-gap-medium);
        padding: var(--provatia-semantic-space-inset-region);
        border: var(--provatia-semantic-size-border-default) solid
          var(--provatia-semantic-color-border-subtle);
        border-radius: var(--provatia-semantic-radius-control);
        background: var(--provatia-semantic-color-surface-sunken);
      }
      [part="read-aloud"] {
        align-self: start;
      }
    `,
  ];

  /** The test feedback to show, each a `qti-test-feedback` element. */
  declare feedback: readonly string[];

  /**
   * The catalog cards of the item view, as it gives them, of which those of
   * the test feedback are presented; none unless the host gives them.
   */
  declare catalogCards: readonly CatalogCard[];

  /**
   * The supports turned on for the candidate, with the parameters the PNP
   * document gives them; none unless the host gives them.
   */
  declare supports: ActiveSupports;

  /**
   * The kernel's base URL, against which the path-absolute asset URLs of
   * the feedback resolve. Nothing is shown until it is set.
   */
  declare base: string | undefined;

  /** The renderers of the feedback's content. */
  declare registry: Registry;

  #sections: readonly ContentPart[] = [];
  readonly #readAloud = new ReadAloudControl(this, () => this.#roots);
  /** The catalog cards of the sections. */
  #cards: DocumentCards | undefined;
  /** The sections whose presentation was last applied. */
  #presented: readonly ContentPart[] | undefined;
  /** The presentation the supports ask for. */
  readonly #presentation = new AppliedPresentation(this);
  /** Settles once the presentation last asked for is applied. */
  #presenting: Promise<unknown> = Promise.resolve();

  constructor() {
    super();
    this.feedback = [];
    this.catalogCards = [];
    this.supports = NO_SUPPORTS;
    this.base = undefined;
    this.registry = defaultRegistry;
  }

  /** The roots of the feedback shown. */
  get #roots(): ShadowRoot[] {
    return this.#sections.map(({ root }) => root);
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    const change = contentChange(this, changed, ["feedback", "catalogCards"]);
    if (change === "renewed") {
      for (const root of this.#roots) {
        renewAssets(root, [this.feedback, this.catalogCards]);
      }
    } else if (change === "replaced") {
      this.#readAloud.stop();
      this.#sections = [];
      this.#cards = undefined;
      if (this.base === undefined) {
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
        const sections = this.feedback.map((markup) => {
          const feedback = qtiElement(
            markup,
            "qti-test-feedback",
            "a test feedback's markup",
          );
          const host = document.createElement("div");
          return contentPart(host, [feedback], [feedback], setting);
        });
        this.#sections = sections;
        this.#cards = new DocumentCards(
          this,
          sections.map(({ root }, index) => [
            root,
            { kind: "test_feedback", index },
          ]),
          () => this.#sections === sections,
        );
      } catch (error) {
        this.dispatchEvent(new RenderingFailedEvent(asError(error)));
      }
    }
  }

  /**
   * Resolves once the feedback is rendered, its stylesheets have loaded or
   * failed to, its catalog cards are presented, and the presentation the supports ask for is applied.
   */
  protected override async getUpdateComplete(): Promise<boolean> {
    const complete = await super.getUpdateComplete();
    await Promise.all(this.#sections.map(({ styled }) => styled));
    await this.#cards?.shown;
    await this.#presenting;
    return complete;
  }

  /**
   * Shows each catalog card while the supports turn its support on, and applies
   * the presentation they ask for.
   */
  protected override updated(changed: PropertyValues<this>): void {
    const { supports } = this;
    if (changed.has("supports") || this.#presented !== this.#sections) {
      this.#presented = this.#sections;
      this.#presenting = this.#presentation
        .apply(supports, this.#roots, undefined)
        .catch((error: unknown) => {
          this.dispatchEvent(new RenderingFailedEvent(asError(error)));
        });
    }
    this.#cards?.show(supports);
  }

  protected override render() {
    if (this.#sections.length === 0) {
      return nothing;
    }
    const locale = this.localeShown;
    if (locale === undefined) {
      return nothing;
    }
    const { language, strings } = locale;
    return html`<section part="feedback" aria-labelledby="label">
      <span id="label" lang=${language} hidden>
        ${strings.later.feedback.label}
      </span>
      ${this.#readAloud.button(strings.readAloud.startFeedback)}
      ${this.#sections.map(({ host }) => host)}
    </section>`;
  }
}

customElements.define("provatia-test-feedback", ProvatiaTestFeedback);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-test-feedback": ProvatiaTestFeedback;
  }
}
