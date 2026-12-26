import { css } from "lit";

/**
 * The ground of a picture of the content, and the colour of its text in its
 * place where it does not load: those of a light page, for which pictures are
 * drawn, on a dark page and in the system's forced colours too, where black
 * lines on a transparent ground would vanish. A stylesheet of the content that
 * gives its pictures a ground keeps it.
 */
export const PICTURE = css`
  :where(img, canvas) {
    background: var(--provatia-semantic-color-surface-picture);
    color: var(--provatia-semantic-color-text-on-picture);
    color-scheme: light;
    forced-color-adjust: none;
  }
`;
