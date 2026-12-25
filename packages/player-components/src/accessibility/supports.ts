/**
 * What a host needs besides the item renderer for a candidate who has
 * supports: which of them the candidate turns on and off, the control that
 * does, and the variant and the colours that they ask of what stands around
 * the item. It loads with the first attempt that names a support, as
 * `@provatia/player-components/supports`; importing it defines
 * `<provatia-support-toggle>`.
 */
export { toggledSupports } from "./toggled-supports.js";
export { surroundingColors } from "./pnp-presentation.js";
export { supportedVariant, VariantOverride } from "./theme-variant.js";
export { ProvatiaSupportToggle } from "../shell/support-toggle.js";
