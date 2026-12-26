import { css } from "lit";

/**
 * The styles of the shell components that show text: a block in the body's
 * font and line height, whose paragraphs keep no margin, and whose words go on
 * in the next line where they are wider than the page, as those of a heading
 * are on a phone with large text. Each component sets its colour and size.
 */
export const TEXT_STYLES = css`
  :host {
    display: block;
    font-family: var(--provatia-semantic-font-family-body);
    line-height: var(--provatia-semantic-font-line-height-body);
    overflow-wrap: anywhere;
  }
  p {
    margin: 0;
  }
`;
