import { css } from "lit";

/**
 * The fonts of content in Japanese, whose kanji have forms of their own,
 * Korean, and Arabic, and the height of a line in Arabic, which has vowel marks
 * over and under its letters: on the host, where a shadow root holds the
 * content, and on what declares the language within it, there weaker than any
 * other rule, so that a stylesheet of the content can set another for an
 * element and all that it holds. A question and the title of feedback take the
 * height from their tokens, which reach the shadow root of an interaction,
 * where Firefox and WebKit match no `:lang()` of a language stated outside it.
 */
export const LANGUAGE_FONTS = css`
  :host(:lang(ja)),
  :where([lang|="ja"]) {
    font-family: var(--provatia-semantic-font-family-japanese);
  }
  :host(:lang(ko)),
  :where([lang|="ko"]) {
    font-family: var(--provatia-semantic-font-family-korean);
  }
  :host(:lang(ar)),
  :where([lang|="ar"]) {
    font-family: var(--provatia-semantic-font-family-arabic);
    line-height: var(--provatia-semantic-font-line-height-arabic);
    --provatia-semantic-font-line-height-heading: var(
      --provatia-semantic-font-line-height-arabic
    );
    --provatia-semantic-font-line-height-question: var(
      --provatia-semantic-font-line-height-arabic
    );
  }
`;
