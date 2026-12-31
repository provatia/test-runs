import { PICK } from "@provatia/tokens/parts/pick";
import { css, html, type PropertyValues } from "lit";

import { activates } from "./activation.js";
import { referencedElements } from "./aria.js";
import { associable, type Associable } from "./associations.js";
import { CHOICES_POSITION_STYLES } from "./choices-position-styles.js";
import { answerLabel } from "./field-interaction.js";
import { GAP_FILLING_STYLES, GapFilling } from "./gap-filling.js";
import {
  INTERACTION_STYLES,
  InteractionElement,
} from "./interaction-element.js";
import { slotted, slottedContent } from "./slotted.js";

/** A gap of the passage, with the element that shows it. */
interface Gap extends Associable {
  readonly shown: HTMLElement;
  /** The hidden element that says the gap's place among those of the item. */
  readonly place: HTMLElement;
  /** Whether content names the gap, which keeps that name when empty. */
  readonly isNamed: boolean;
}

/**
 * The gap match interaction: the candidate fills the gaps of a passage with
 * its choices, each gap with one, up to `max-associations`, each choice in
 * as many gaps as its `match-max`, and only with those the match groups
 * allow (INT-030), as {@link GapFilling} places them. A gap shows the
 * choice it holds. The gaps stay in the running text, where the item's
 * stylesheets reach them. The host is a group named by the prompt. The
 * choices stand above the passage, or where a class `qti-choices-<side>`
 * of the QTI 3 shared vocabulary places them, as wide as its
 * `data-choices-container-width`.
 */
class ProvatiaGapMatchInteraction extends InteractionElement {
  static override styles = [
    INTERACTION_STYLES,
    PICK,
    CHOICES_POSITION_STYLES,
    ...GAP_FILLING_STYLES,
    css`
      :host {
        display: block;
      }
    `,
  ];

  #choices: ReadonlyMap<string, Associable> = new Map();
  /** The gaps of the passage, by identifier, in the order of the text. */
  #gaps: ReadonlyMap<string, Gap> = new Map();
  /**
   * The hidden element that says of each empty gap that it is, beside its
   * place.
   */
  #emptyLabel: HTMLElement = document.createElement("span");
  #filling: GapFilling = new GapFilling(this, [], []);

  /**
   * Renders the prompt, the content of the choices, and the passage, each gap
   * of which it makes a control.
   */
  protected override renderContent(): void {
    const children = [...this.interaction.children];
    const choices = children.filter(
      (child) =>
        child.localName === "qti-gap-text" || child.localName === "qti-gap-img",
    );
    const prompt = this.promptContent();
    const passage = slotted(
      "div",
      "passage",
      this.context.renderChildren(this.interaction, [
        ...children.filter((child) => child.localName === "qti-prompt"),
        ...choices,
      ]),
    );
    this.#choices = new Map(
      choices
        .map((choice) => associable(this, choice))
        .map((choice) => [choice.identifier, choice]),
    );
    const gaps = new Map(
      [...this.interaction.querySelectorAll("qti-gap")].map((gap) => [
        gap.getAttribute("identifier") ?? "",
        gap,
      ]),
    );
    this.#gaps = new Map(
      [
        ...passage.querySelectorAll<HTMLElement>("[data-choice-identifier]"),
      ].flatMap((shown) => {
        const element = gaps.get(shown.dataset["choiceIdentifier"] ?? "");
        return element === undefined
          ? []
          : [this.#gapOf(element, shown)].map(
              (gap) => [gap.identifier, gap] as const,
            );
      }),
    );
    this.#emptyLabel = this.#label(this.locale.strings.gapMatch.empty);
    this.#filling = new GapFilling(
      this,
      [...this.#choices.values()],
      [...this.#gaps.values()],
    );
    this.replaceChildren(
      ...prompt,
      ...[...this.#choices.values()].map((choice, index) =>
        slottedContent(
          "span",
          `choice-${String(index)}`,
          this.context.renderChildren(choice.element),
          choice.element,
        ),
      ),
      passage,
      ...[...this.#gaps.values()].map(({ place }) => place),
      this.#emptyLabel,
    );
    this.groupHost("group");
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    super.willUpdate(changed);
    if (!this.hasUpdated || changed.has("response") || changed.has("nameOf")) {
      this.#fillGaps();
    }
  }

  /**
   * Marks each gap `aria-disabled` while the interaction is read-only, as
   * a control that refuses its activation, and the gap under a dragged
   * choice as its drop target.
   */
  protected override updated(): void {
    for (const gap of this.#gaps.values()) {
      gap.shown.ariaDisabled = this.readOnly ? "true" : null;
      gap.shown.toggleAttribute(
        "data-drop-target",
        this.#filling.dropTarget === gap,
      );
    }
  }

  /**
   * A hidden element that says `words` in the locale's language. It is to be a
   * child of the component, in the tree of the gaps, which an element
   * reference reaches.
   */
  #label(words: string): HTMLElement {
    const label = document.createElement("span");
    label.slot = "labels";
    label.hidden = true;
    label.lang = this.locale.language;
    label.textContent = words;
    return label;
  }

  /**
   * The gap `element` declares, shown by `shown`: a control taking one
   * choice, whatever its `match-max`, and the choices its match group
   * names.
   */
  #gapOf(element: Element, shown: HTMLElement): Gap {
    shown.setAttribute("role", "button");
    shown.tabIndex = 0;
    const gap = {
      ...associable(this, element),
      matchMax: 1,
      shown,
      place: this.#label(answerLabel(element, this.locale.strings)),
      isNamed:
        shown.hasAttribute("aria-label") ||
        shown.hasAttribute("aria-labelledby"),
    };
    shown.addEventListener("click", () => this.#filling.pressGap(gap));
    shown.addEventListener("keydown", (event) => {
      if (activates(event)) {
        this.#filling.pressGap(gap);
      }
    });
    return gap;
  }

  /**
   * Shows in each gap the content of the choice it holds, if any. A gap that
   * content does not name is named by its place and that choice, or the
   * locale's `gapMatch.empty`, and one that content names is described by the
   * choice. A choice with a formula is said by its name, which the gap holds
   * hidden.
   */
  #fillGaps(): void {
    const held = new Map(
      this.#filling.filling.pairs.map(([choice, gap]) => [gap, choice]),
    );
    for (const gap of this.#gaps.values()) {
      const choice = this.#choices.get(held.get(gap.identifier) ?? "");
      const content = document.createElement("span");
      if (choice !== undefined) {
        content.append(this.context.renderChildren(choice.element));
      }
      gap.shown.replaceChildren(content);
      const name = choice && this.nameOf?.(choice.element);
      let said = content;
      if (name !== undefined) {
        said = document.createElement("span");
        said.hidden = true;
        said.textContent = name;
        gap.shown.append(said);
      }
      if (choice === undefined) {
        gap.shown.removeAttribute("data-filled");
      } else {
        gap.shown.dataset["filled"] = "";
      }
      if (gap.isNamed) {
        gap.shown.ariaDescribedByElements = [
          ...referencedElements(gap.element, "aria-describedby", this),
          ...(choice === undefined ? [] : [said]),
        ];
      } else {
        gap.shown.ariaLabelledByElements = [
          gap.place,
          choice === undefined ? this.#emptyLabel : said,
        ];
      }
    }
  }

  protected override render() {
    return html` ${this.promptTemplate()}
      <div class="layout">
        ${this.#filling.choicesTemplate(
          this.getRootNode() as Document | ShadowRoot,
          (stack) =>
            stack
              .map((element) => {
                const shown = element.closest<HTMLElement>(
                  "[data-choice-identifier]",
                );
                const gap = this.#gaps.get(
                  shown?.dataset["choiceIdentifier"] ?? "",
                );
                return gap?.shown === shown ? gap : undefined;
              })
              .find((gap) => gap !== undefined),
        )}
        <div part="passage" class="target">
          <slot name="passage"></slot>
        </div>
      </div>
      <slot name="labels"></slot>
      ${this.messagesTemplate()}`;
  }
}

customElements.define(
  "provatia-gap-match-interaction",
  ProvatiaGapMatchInteraction,
);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-gap-match-interaction": ProvatiaGapMatchInteraction;
  }
}
