/**
 * The design tokens of the Provatia player: the stylesheet of their CSS
 * custom properties, the names of the semantic ones, and the variants of the
 * default theme. The stylesheet is also `@provatia/tokens/tokens.css`, the
 * token files are under `@provatia/tokens/tokens/`, the parts that every
 * interface wears under `@provatia/tokens/parts/`, and what its icons draw in
 * `@provatia/tokens/icons`.
 *
 * @packageDocumentation
 */
import { BUILT_STYLESHEET } from "./built-stylesheet.js";

/**
 * The CSS custom properties of the tokens, the rules of `tokens.css`.
 *
 * @example
 * ```ts
 * import { STYLESHEET } from "@provatia/tokens";
 *
 * // Applies the tokens to a page whose bundler does not import CSS.
 * const style = document.createElement("style");
 * style.textContent = STYLESHEET;
 * document.head.prepend(style);
 * ```
 */
export const STYLESHEET: string = BUILT_STYLESHEET;

/**
 * The names of the semantic tokens, as CSS custom properties, which every
 * component shares and a host's theme sets.
 *
 * @example
 * ```ts
 * import { SEMANTIC_TOKENS } from "@provatia/tokens";
 *
 * // The values the page gives the semantic tokens at its root.
 * const style = getComputedStyle(document.documentElement);
 * console.log(SEMANTIC_TOKENS.map((name) => style.getPropertyValue(name)));
 * ```
 */
export const SEMANTIC_TOKENS: readonly string[] = [
  ...new Set(STYLESHEET.match(/--provatia-semantic-[a-z0-9-]+(?=:)/g)),
];

export { type Variant, VARIANTS } from "./variants.js";
