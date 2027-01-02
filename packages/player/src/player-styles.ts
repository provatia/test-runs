import { BUTTON } from "@provatia/tokens/parts/button";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { css, type CSSResultGroup } from "lit";

/**
 * How the regions of the player lie on the screen: the tools, what is saved,
 * and the time in one bar at the top, the question in the middle, and the
 * notices and the moves at the foot.
 */
export const PLAYER_STYLES: CSSResultGroup = [
  BUTTON,
  FOCUS,
  css`
    :host {
      display: flex;
      flex-direction: column;
      background: var(--provatia-semantic-color-surface-default);
      color: var(--provatia-semantic-color-text-default);
      font-family: var(--provatia-semantic-font-family-body);
      font-size: var(--provatia-semantic-font-size-body);
      line-height: var(--provatia-semantic-font-line-height-body);
    }
    [hidden] {
      display: none !important;
    }
    /* The bar above the question, and the moves below it, stay in sight where
     they leave the question its room, over the tools and the panels too, which
     scroll with it. Where they do not, the notices alone do. */
    .top,
    .bottom {
      position: sticky;
      z-index: 2;
      background: var(--provatia-semantic-color-surface-default);
    }
    .top {
      top: 0;
      padding-block: var(--provatia-semantic-space-gap-small);
      padding-inline: var(--provatia-semantic-space-inset-region);
    }
    /* The tools at the start, and at the end what is saved and the time, on
     the line of the first row of tools. */
    .bar.top {
      display: flex;
      align-items: flex-start;
      justify-content: space-between;
      gap: var(--provatia-semantic-space-gap-large);
    }
    /* Where there is no room for both on a line, what is saved and the time
     stay in sight alone, and the tools follow. */
    .bar:not(.top) {
      display: contents;
    }
    .states {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: var(--provatia-semantic-space-gap-medium);
      min-height: var(--provatia-semantic-size-target);
    }
    .bar.top > .states {
      flex: none;
      max-width: 50%;
      margin-inline-start: auto;
    }
    .bottom {
      bottom: calc(-1 * var(--provatia-component-bar-past-edge));
    }
    /* Where there are no moves to keep in sight, as on the page before the
     end, the notices follow what is shown and cover none of it. */
    .bottom:has([part="navigation"][hidden]) {
      position: static;
    }
    .top[data-scrolls],
    .bottom[data-at-end] {
      position: static;
    }
    /* On a phone on its side half of the screen is six lines of text. */
    @media (height < 30rem) {
      .top,
      .bottom:not([data-scrolls]) {
        position: static;
      }
    }
    /* Above what content may lay over the question, with its own styles. */
    [part="header"],
    .bar > [part="toolbar"],
    [part="footer"] {
      z-index: 1;
    }
    .bar:not(.top) > [part="toolbar"] {
      padding-inline: var(--provatia-semantic-space-inset-region);
    }
    [part="item"],
    [part="check"] {
      flex: 1;
      box-sizing: border-box;
      width: 100%;
      max-width: calc(
        var(--provatia-semantic-size-question) + 2 *
          var(--provatia-semantic-space-inset-region)
      );
      margin-inline: auto;
      padding-block: var(--provatia-semantic-space-gap-section);
      padding-inline: var(--provatia-semantic-space-inset-region);
    }
    /* A stimulus stands beside its question, each as wide as a question
     alone. */
    [part="item"][data-wide] {
      max-width: calc(
        2 * var(--provatia-semantic-size-question) +
          var(--provatia-semantic-space-gap-large) + 2 *
          var(--provatia-semantic-space-inset-region)
      );
    }
    /* What content fixes to the screen, or raises above all else, stays in
       the question's place, and covers none of the player's controls. */
    [part="item"] {
      transform: translate(0);
    }
    /* Read alone, as the first words of the region of the question: NVDA says
       a region whose own name has just changed as it was before, with all that
       it held. */
    #item-label {
      position: absolute;
      width: var(--provatia-semantic-size-border-default);
      height: var(--provatia-semantic-size-border-default);
      overflow: hidden;
      clip-path: inset(50%);
      white-space: nowrap;
    }
    [part="notices"] {
      box-sizing: border-box;
      max-width: calc(
        var(--provatia-semantic-size-question) + 2 *
          var(--provatia-semantic-space-inset-region)
      );
      margin-inline: auto;
      padding-inline: var(--provatia-semantic-space-inset-region);
    }
    [part="navigation"] {
      padding-block: var(--provatia-semantic-space-gap-small);
      padding-inline: var(--provatia-semantic-space-inset-region);
      border-block-start: var(--provatia-semantic-size-border-default) solid
        var(--provatia-semantic-color-border-subtle);
    }
    /* The player's dialogs are in the top layer, so the region takes no
     place in the column, which a host's element in it takes instead. */
    [part="dialogs"] {
      display: contents;
    }
    provatia-comment {
      margin-block-start: var(--provatia-semantic-space-gap-section);
    }
    /* What stands in the question's place. */
    p {
      margin: 0;
    }
    .over {
      display: grid;
      gap: var(--provatia-semantic-space-gap-medium);
      margin-block-end: var(--provatia-semantic-space-gap-section);
    }
    .over h2 {
      margin: 0;
      font-size: var(--provatia-semantic-font-size-heading);
      font-weight: var(--provatia-semantic-font-weight-heading);
      letter-spacing: var(--provatia-semantic-font-tracking-heading);
      line-height: var(--provatia-semantic-font-line-height-heading);
      overflow-wrap: anywhere;
    }
    /* An empty status takes no place, and stays to be heard. */
    .over p:empty {
      position: absolute;
    }
  `,
];
