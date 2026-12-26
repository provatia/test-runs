import { css } from "lit";

/**
 * The labels of the QTI 3 shared vocabulary's sections 1.2.1.1 to 1.2.1.3
 * and 1.2.9.1 to 1.2.9.2: an element of the class `choice-label`, inside
 * an element that resets the counter `choice-label`, shows its place in
 * the numbering the interaction's class `qti-labels-decimal`,
 * `qti-labels-lower-alpha`, `qti-labels-upper-alpha`, or
 * `qti-labels-cjk-ideographic` names, followed by the suffix of
 * `qti-labels-suffix-period`, `qti-labels-suffix-parenthesis`, or
 * `qti-labels-suffix-none`, a period without one; an interaction without
 * such a class, or of the class `qti-labels-none`, shows no label. A label
 * stands upright in vertical writing.
 */
export const LABEL_STYLES = css`
  .choice-label {
    display: none;
    text-orientation: upright;
  }
  :host(
      :is(
        .qti-labels-decimal,
        .qti-labels-lower-alpha,
        .qti-labels-upper-alpha,
        .qti-labels-cjk-ideographic
      )
    )
    .choice-label {
    display: inline;
    counter-increment: choice-label;
  }
  :host(.qti-labels-decimal) .choice-label::before {
    content: counter(choice-label, decimal);
  }
  :host(.qti-labels-lower-alpha) .choice-label::before {
    content: counter(choice-label, lower-alpha);
  }
  :host(.qti-labels-upper-alpha) .choice-label::before {
    content: counter(choice-label, upper-alpha);
  }
  :host(.qti-labels-cjk-ideographic) .choice-label::before {
    content: counter(choice-label, cjk-ideographic);
  }
  .choice-label::after {
    content: ".";
  }
  :host(.qti-labels-suffix-parenthesis) .choice-label::after {
    content: ")";
  }
  :host(.qti-labels-suffix-none) .choice-label::after {
    content: none;
  }
`;
