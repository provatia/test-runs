/**
 * The variants of the default theme, which the attribute
 * `data-provatia-variant` names.
 *
 * @example
 * ```ts
 * import { VARIANTS } from "@provatia/tokens";
 *
 * // Lets the candidate choose the variant the page is shown in.
 * const choice = document.createElement("select");
 * for (const variant of VARIANTS) {
 *   choice.add(new Option(variant));
 * }
 * choice.addEventListener("change", () => {
 *   document.documentElement.dataset["provatiaVariant"] = choice.value;
 * });
 * ```
 */
export const VARIANTS = ["light", "dark", "high-contrast"] as const;

/**
 * A variant of the default theme.
 */
export type Variant = (typeof VARIANTS)[number];
