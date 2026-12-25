import { css } from "lit";

/**
 * The styles of the shell components that show text: a block in the body's
 * font and line height, whose paragraphs keep no margin. Each component
 * sets its colour and size.
 */
export const TEXT_STYLES = css`
  :host {
    display: block;
    font-family: var(--provatia-semantic-font-family-body);
    line-height: var(--provatia-semantic-font-line-height-body);
  }
  p {
    margin: 0;
  }
`;
