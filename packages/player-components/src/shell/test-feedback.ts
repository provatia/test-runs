import { BUTTON } from "@provatia/tokens/parts/button";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { css, html, nothing, type PropertyValues } from "lit";

import { contentChange, isContentChanged } from "../content/content-changes.js";
import { qtiElement } from "../content/content-document.js";
import { contentPart } from "../content/content-part.js";
import { FeedbackElement } from "./feedback-element.js";
import { TEXT_STYLES } from "./text-styles.js";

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
export class ProvatiaTestFeedback extends FeedbackElement {
  static override properties = {
    feedback: { attribute: false, hasChanged: isContentChanged },
  };

  static override styles = [
    TEXT_STYLES,
    FOCUS,
    BUTTON,
    css`
      :host {
        color: var(--provatia-semantic-color-text-default);
        font-size: var(--provatia-semantic-font-size-body);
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
      /* It takes no gap before it says anything. */
      [part="voiceless"]:not(:has(*)) {
        position: absolute;
      }
    `,
  ];

  /** The test feedback to show, each a `qti-test-feedback` element. */
  declare feedback: readonly string[];

  constructor() {
    super();
    this.feedback = [];
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    const { feedback, catalogCards } = this;
    this.follow(
      contentChange(this, changed, ["feedback", "catalogCards"]),
      [feedback, catalogCards],
      (setting) =>
        feedback.map((markup, index) => {
          const shown = qtiElement(
            markup,
            "qti-test-feedback",
            "a test feedback's markup",
          );
          return {
            ...contentPart(
              document.createElement("div"),
              [shown],
              [shown],
              setting,
            ),
            document: { kind: "test_feedback", index },
          };
        }),
    );
  }

  protected override render() {
    const locale = this.localeShown;
    if (this.parts.length === 0 || locale === undefined) {
      return nothing;
    }
    const { language, strings } = locale;
    return html`<section part="feedback" aria-labelledby="label">
      <span id="label" lang=${language} hidden>
        ${strings.later.feedback.label}
      </span>
      ${this.readAloud.button(strings.readAloud.startFeedback)}
      ${this.parts.map(({ host }) => host)}
    </section>`;
  }
}

customElements.define("provatia-test-feedback", ProvatiaTestFeedback);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-test-feedback": ProvatiaTestFeedback;
  }
}
