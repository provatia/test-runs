/** What a page says while it awaits an answer. */
import { css, html, type TemplateResult } from "lit";

/** The styles of {@link loading}, and the arrival of what a page shows. */
export const LOADING_STYLES = css`
  @keyframes arrival {
    from {
      opacity: 0;
    }
  }
  /* Told once it has lasted, as most answers are there before. */
  .late {
    animation: arrival var(--provatia-semantic-motion-duration-arrival)
      calc(5 * var(--provatia-semantic-motion-duration-arrival)) both;
  }
`;

/** Says, in `reading`, that an answer is awaited, once it has been for a second. */
export function loading({
  reading,
}: {
  readonly reading: string;
}): TemplateResult {
  return html`<p class="beside late" role="status">${reading}</p>`;
}
