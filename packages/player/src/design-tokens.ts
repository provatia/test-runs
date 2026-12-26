import { STYLESHEET } from "@provatia/tokens";

/**
 * The stylesheet of the design tokens, in a layer, so that whatever the host
 * page writes outside of layers overrides it.
 */
const TOKENS = new CSSStyleSheet();
TOKENS.replaceSync(`@layer provatia{${STYLESHEET}}`);

/**
 * Gives the design tokens to the page, and to the shadow root of the page that
 * `player` stands in, if any: the page's rules reach no element there, such as
 * a player that names a variant.
 */
export function applyTokens(player: Element): void {
  for (const root of [
    document,
    player.getRootNode() as Document | ShadowRoot,
  ]) {
    if (!root.adoptedStyleSheets.includes(TOKENS)) {
      root.adoptedStyleSheets.push(TOKENS);
    }
  }
}
