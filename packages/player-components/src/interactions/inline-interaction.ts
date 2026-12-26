import { css } from "lit";

/**
 * The layout of an interaction in the running text, its first child the
 * line of its controls: that line sits on the baseline of the text around
 * it, as the first item of a column does, and the messages of the
 * constraints beneath it. The controls alone set the interaction's width,
 * so that a message moves no text of the line; a message wider than the
 * controls runs on past their end, or, where that is past the end of the
 * content, past their start, below the text of the line. It wraps at half the
 * width of the narrowest column, so that one of the two has room for it. A
 * field fills the width of the interaction, which a class
 * `qti-input-width-<n>` of the shared vocabulary may set.
 */
export const INLINE_INTERACTION_STYLES = css`
  :host {
    display: inline-flex;
    flex-direction: column;
    max-width: 100%;
  }
  .provatia-field-control {
    min-inline-size: max(var(--provatia-semantic-size-target), 100%);
  }
  .messages {
    display: flex;
    contain: inline-size;
  }
  ::slotted([slot="messages"]) {
    flex-shrink: 0;
    max-inline-size: max(100%, 0.5 * var(--provatia-semantic-size-column));
  }
  :host([data-message-before]) .messages {
    justify-content: flex-end;
  }
`;

/**
 * Has the messages of `interaction`, one in the running text, run past the
 * start of its controls where they would run past the end of the content.
 */
export function placeMessages(interaction: HTMLElement): void {
  const root = interaction.getRootNode();
  const messages = interaction.querySelector(':scope > [slot="messages"]');
  if (!(root instanceof ShadowRoot) || !messages?.hasChildNodes()) {
    return;
  }
  interaction.removeAttribute("data-message-before");
  const content = root.host.getBoundingClientRect();
  const shown = messages.getBoundingClientRect();
  interaction.toggleAttribute(
    "data-message-before",
    shown.right > content.right || shown.left < content.left,
  );
}
