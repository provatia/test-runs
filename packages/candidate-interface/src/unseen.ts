import { css } from "lit";

/** What is read by a screen reader, and shown to the keyboard alone. */
export const UNSEEN = css`
  .unseen:not(button:focus) {
    position: absolute;
    width: var(--provatia-semantic-size-border-default);
    height: var(--provatia-semantic-size-border-default);
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
`;
