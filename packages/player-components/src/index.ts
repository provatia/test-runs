/**
 * The item renderer and the components of the Provatia player, as custom
 * elements named `provatia-*`. Importing the package defines them, but for
 * those that `loadLaterComponents` loads.
 *
 * @packageDocumentation
 */
export type {
  AttemptReview,
  AvailableMoves,
  ItemKey,
  QtiValue,
  RemainingTime,
  ResponseConstraint,
  ResponseId,
} from "@provatia/kernel-client";
export type { Move } from "@provatia/attempt-controller";
export {
  initialSupports,
  NO_SUPPORTS,
  toggledSupports,
} from "./accessibility/active-supports.js";
export type {
  ActiveSupports,
  AppliedSupport,
} from "./accessibility/active-supports.js";
export { readPnpDocument } from "./accessibility/pnp-document.js";
export { announcedTools } from "./accessibility/tools.js";
export type { AnnouncedTool } from "./accessibility/tools.js";
export {
  supportedColors,
  supportedVariant,
  VariantOverride,
} from "./accessibility/theme-variant.js";
export type { PnpDocument } from "./accessibility/pnp-document.js";
export { withoutGrants } from "./content/content-changes.js";
export { defaultRegistry } from "./item/default-registry.js";
export {
  InteractionConstructionError,
  InvalidItemMarkupError,
  UnloadableImageError,
  UnreadableResponseError,
} from "./errors.js";
export {
  CheckAnswersEvent,
  EndTestEvent,
  FlagItemEvent,
  MediaPlayedEvent,
  NavigateEvent,
  RenderingFailedEvent,
  ResponseChangedEvent,
  ResponseDelayedEvent,
  ResponseKeptEvent,
  SaveCommentEvent,
  SubmitItemEvent,
  ToggleSupportEvent,
} from "./events.js";
// Types alone, so that their code loads with the highlights.
export type {
  ChangeHighlightEvent,
  HighlightTextEvent,
} from "./highlights/highlights.js";
export { interactionRenderer } from "./interactions/renderer.js";
export type {
  InteractionComponent,
  ItemStatus,
  PortableCustomInteractionComponent,
} from "./interactions/renderer.js";
export { ProvatiaItem } from "./item/item.js";
// Types alone, as their code loads by loadLaterComponents.
export type {
  ProvatiaAnswerCheck,
  ProvatiaComment,
  ProvatiaModalFeedback,
  ProvatiaReview,
  ProvatiaTestFeedback,
} from "./shell/later-components.js";
export { loadLaterComponents } from "./shell/later-components-loading.js";
export type {
  Locale,
  QuestionNumbers,
  Strings,
  TimeUnit,
} from "./locales/locale.js";
export { loadLocale, shippedLanguage } from "./locales/selection.js";
export { ProvatiaNavigation } from "./shell/navigation.js";
export { ProvatiaNotices } from "./shell/notices.js";
export type { MinimumTimeHold } from "./shell/notices.js";
export { ProvatiaProgress } from "./shell/progress.js";
export { numbersOf } from "./shell/questions.js";
export { Registry } from "./content/registry.js";
export type { RenderContext, Renderer, Rendering } from "./content/registry.js";
export type {
  BaseType,
  Cardinality,
  ResponseDeclaration,
} from "./content/response-declaration.js";
export { ProvatiaSaveIndicator } from "./shell/save-indicator.js";
export type { SaveIndicatorState } from "./shell/save-indicator.js";
export { ProvatiaTimers } from "./shell/timers.js";
export { ProvatiaToolbar } from "./shell/toolbar.js";
