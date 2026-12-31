/**
 * What a host needs besides the item renderer for a candidate who has
 * supports: which of them the candidate turns on and off, and what "Display"
 * offers them; the controls of both; and the variant and the colours that the
 * supports ask of what stands around the item. It loads with the first attempt
 * that names a support, as `@provatia/player-components/supports`; importing it
 * defines `<provatia-display>` and `<provatia-support-toggle>`.
 */
export { DisplayOffer } from "./display-offer.js";
export type { DisplayChoice, DisplayColors } from "./display-offer.js";
export { elementNameOf, toggledSupports } from "./toggled-supports.js";
export { surroundingColors } from "./pnp-presentation.js";
export { supportedVariant, VariantOverride } from "./theme-variant.js";
export {
  ChooseDisplayEvent,
  loadDisplayPanel,
  ProvatiaDisplay,
} from "../shell/display.js";
export { ProvatiaSupportToggle } from "../shell/support-toggle.js";
