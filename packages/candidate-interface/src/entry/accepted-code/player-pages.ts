/** The pages that show the player: the attempt, and the review of one. */
import type { AttemptAccess } from "@provatia/platform-client";
import type { PositionChange, ProvatiaPlayer } from "@provatia/player";
import { css, html, type nothing, type TemplateResult } from "lit";

import type { Strings } from "../../locales/locale.ts";

/** The module of the player, which the entry page does without. */
export type PlayerModule = typeof import("@provatia/player");

export type PlayerLocale = Awaited<ReturnType<PlayerModule["loadLocale"]>>;

/**
 * The styles of these pages: the player fills the page below what stands
 * above it, such as the header of a review.
 */
export const PLAYER_STYLES = css`
  main.attempt {
    display: flex;
    flex-direction: column;
    max-width: none;
    gap: 0;
    padding: 0;
    animation: none;
  }
  provatia-player {
    flex: 1;
    width: 100%;
    /* The words of an item break where its author has them break. */
    overflow-wrap: normal;
  }
  .review {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    box-sizing: border-box;
    width: 100%;
    max-width: calc(
      var(--provatia-semantic-size-question) + 2 *
        var(--provatia-semantic-space-inset-region)
    );
    gap: var(--provatia-semantic-space-gap-small);
    margin-inline: auto;
    padding: var(--provatia-semantic-space-inset-region);
  }
`;

/** What the page does as an attempt ends, or is not shown. */
export interface PlayerActions {
  /**
   * Called as the attempt is completed by `change`, every answer saved or
   * not.
   */
  readonly onCompleted: (change: PositionChange, allSaved: boolean) => void;
  /** Called when the kernel refuses the candidate session token. */
  readonly onRefused: () => void;
  /** Called when the attempt cannot be opened for another reason. */
  readonly onUnopened: () => void;
}

/**
 * The element of `player`, in `locale`, of the attempt `access` gives, or
 * of its review.
 */
export function playerOf(
  player: PlayerModule,
  locale: PlayerLocale,
  access: AttemptAccess,
  { onCompleted, onRefused, onUnopened }: PlayerActions,
): TemplateResult {
  // The heading of the page has the focus until the first question comes.
  const giveFocus = ({ currentTarget }: Event) => {
    const shown = currentTarget as ProvatiaPlayer;
    if (shown.parentElement?.querySelector("h1")?.matches(":focus") === true) {
      void shown.focusQuestion();
    }
  };
  return html`<provatia-player
    base-url=${access.kernel_url}
    token=${access.candidate_session_token}
    .locale=${locale}
    @provatia-attempt-loaded=${(event: Event) => {
      if (
        event instanceof player.AttemptLoadedEvent &&
        event.position !== undefined
      ) {
        giveFocus(event);
      }
    }}
    @provatia-position-changed=${giveFocus}
    @provatia-attempt-completed=${(event: Event) => {
      if (event instanceof player.AttemptCompletedEvent) {
        onCompleted(event.change, event.allSaved);
      }
    }}
    @provatia-player-failed=${(event: Event) => {
      if (!(event instanceof player.PlayerFailedEvent)) {
        return;
      }
      const { error, isOpening } = event;
      if (error instanceof player.ProblemError && error.status === 401) {
        onRefused();
      } else if (isOpening) {
        onUnopened();
      }
    }}
  ></provatia-player>`;
}

/** The attempt in `player`, whose heading is read and not shown. */
export function attemptPage(
  words: Strings["attempt"],
  player: TemplateResult | typeof nothing,
): TemplateResult {
  return html`<main class="attempt">
    <h1 class="unseen" tabindex="-1">${words.title}</h1>
    ${player}
  </main>`;
}

/** The review of an attempt in `player`, which `onBack` leaves. */
export function reviewPage(
  words: Strings["review"],
  player: TemplateResult | typeof nothing,
  onBack: () => void,
): TemplateResult {
  return html`<main class="attempt">
    <header class="review">
      <h1 tabindex="-1">${words.title}</h1>
      <button class="provatia-button" @click=${onBack}>
        ${words.toResult}
      </button>
    </header>
    ${player}
  </main>`;
}
