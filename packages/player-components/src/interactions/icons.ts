import { html } from "lit";

/**
 * The grip of an element dragged by a pointer: two columns of three dots,
 * filled by the `fill` of the class `grip`.
 */
export const GRIP_ICON = html`<svg
  class="provatia-icon grip"
  viewBox="0 0 20 20"
  aria-hidden="true"
>
  <circle cx="7.5" cy="5" r="1.5" />
  <circle cx="12.5" cy="5" r="1.5" />
  <circle cx="7.5" cy="10" r="1.5" />
  <circle cx="12.5" cy="10" r="1.5" />
  <circle cx="7.5" cy="15" r="1.5" />
  <circle cx="12.5" cy="15" r="1.5" />
</svg>`;

/**
 * The joint of two choices paired: a line between two dots, stroked by the
 * `stroke` of the class `joint`, and read aloud between them as `name`,
 * a word of `language`.
 */
export const pairIcon = (name: string, language: string) =>
  html`<svg
    class="provatia-icon joint"
    viewBox="0 0 20 20"
    role="img"
    aria-label=${name}
    lang=${language}
  >
    <circle cx="4" cy="10" r="2" />
    <path d="M6 10h8" />
    <circle cx="16" cy="10" r="2" />
  </svg>`;
