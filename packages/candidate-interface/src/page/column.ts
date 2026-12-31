import { css } from "lit";

/**
 * The column in the middle of the screen that a page's `main` and the choice of
 * the language above it fill.
 */
export const COLUMN = css`
  .language,
  main {
    box-sizing: border-box;
    width: 100%;
    max-width: calc(
      var(--provatia-semantic-size-page) + 2 *
        var(--provatia-semantic-space-inset-region)
    );
    margin-inline: auto;
    padding-inline: var(--provatia-semantic-space-inset-region);
  }
  /* With text at 200%, an Indonesian word is longer than a line of a phone.
     It breaks, and the parts of the page get no wider than the page. */
  main {
    overflow-wrap: anywhere;
  }
`;
