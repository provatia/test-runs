import { css } from "lit";

/**
 * The vertical writing of the QTI 3 shared vocabulary's sections 1.2.1.9,
 * 1.2.2.3, 1.2.3.4, and 1.2.7.3: an interaction of the class
 * `qti-writing-orientation-vertical-rl` is laid out in lines from top to
 * bottom that follow one another from right to left, and one of
 * `qti-writing-orientation-vertical-lr` from left to right.
 */
export const VERTICAL_WRITING_STYLES = css`
  :host(.qti-writing-orientation-vertical-rl) {
    writing-mode: vertical-rl;
  }
  :host(.qti-writing-orientation-vertical-lr) {
    writing-mode: vertical-lr;
  }
`;
