import { STYLESHEET } from "@provatia/tokens";

/**
 * Adds the stylesheet of the design tokens to the start of the document's
 * head, once, so that every stylesheet of the host page comes after it and
 * overrides it.
 */
export function applyTokens(): void {
  if (document.head.querySelector("style[data-provatia-tokens]") !== null) {
    return;
  }
  const style = document.createElement("style");
  style.dataset["provatiaTokens"] = "";
  style.textContent = STYLESHEET;
  document.head.prepend(style);
}
