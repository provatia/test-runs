import { html } from "lit";

import type { Strings } from "../locales/locale.js";
import { referencedElements } from "./aria.js";
import { InteractionElement } from "./interaction-element.js";

/** What stands in the text as its gaps, to type in, choose for, or fill. */
const GAPS =
  "qti-text-entry-interaction, qti-inline-choice-interaction, qti-gap";

/**
 * What names `answered`, a field or a gap that content does not name: the
 * locale's `answer.label`, or, of one gap of several in the item, its place
 * among them, those the content names counted too.
 */
export function answerLabel(answered: Element, { answer }: Strings): string {
  const gaps = [...answered.ownerDocument.querySelectorAll(GAPS)];
  const place = gaps.indexOf(answered) + 1;
  return place > 0 && gaps.length > 1
    ? answer.place(place, gaps.length)
    : answer.label;
}

/**
 * The role a component gives a field it shows, a list, a text box, or a
 * range, whether it is read-only, and its descriptions and validity, to
 * which the messages of the constraints belong, which the component sets
 * from content's attributes, the interaction's, and its own state.
 */
export const FIELD_STATES: ReadonlySet<string> = new Set([
  "role",
  "aria-describedby",
  "aria-invalid",
  "aria-readonly",
]);

/**
 * An interaction that the candidate answers in a field, a text box, a list, or
 * a range, which carries the interaction's ARIA attributes in place of the
 * host.
 */
export abstract class FieldInteraction extends InteractionElement {
  /**
   * The field, once rendered; none where the component shows a group of
   * several, which the host then stands for.
   */
  protected abstract describedField(): HTMLElement | null;

  override focus(options?: FocusOptions): void {
    this.describedField()?.focus(options);
  }

  /**
   * What the component itself has describe the field, between the descriptions
   * the interaction declares and the messages; nothing by default.
   */
  protected fieldDescriptions(): readonly Element[] {
    return [];
  }

  /**
   * Describes the field, once rendered, by the descriptions the interaction
   * declares, the component's own, and then `messages`, its `aria-invalid` the
   * interaction's while no message of the kernel's shows.
   */
  protected override describe(
    messages: readonly Element[],
    isInvalid: boolean,
  ): void {
    const field = this.describedField();
    if (field === null) {
      super.describe(messages, isInvalid);
      return;
    }
    super.describe([], false);
    const descriptions = [
      ...referencedElements(this.interaction, "aria-describedby", this),
      ...this.fieldDescriptions(),
      ...messages,
    ];
    // An empty list would leave an empty attribute on the field.
    field.ariaDescribedByElements =
      descriptions.length === 0 ? null : descriptions;
    field.ariaInvalid = isInvalid
      ? "true"
      : this.interaction.getAttribute("aria-invalid");
  }

  /**
   * The hidden name of a field that content does not name, as
   * {@link answerLabel} has it, which the field refers to as `answer-label`.
   */
  protected answerLabelTemplate() {
    return html`<span id="answer-label" lang=${this.locale.language} hidden
      >${answerLabel(this.interaction, this.locale.strings)}</span
    >`;
  }
}
