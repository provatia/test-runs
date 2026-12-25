/**
 * A component was given QTI markup it cannot show: XML that is not well
 * formed; a document other than the item, stimulus, rubric block, or test
 * feedback it shows; or a response declaration without a cardinality, or
 * with a cardinality or base type QTI does not define. A `RenderingFailedEvent`
 * reports it.
 *
 * @example
 * ```ts
 * import {
 *   InvalidItemMarkupError,
 *   RenderingFailedEvent,
 *   loadLocale,
 * } from "@provatia/player-components";
 *
 * const item = document.createElement("provatia-item");
 * item.locale = await loadLocale(["en"]);
 * item.addEventListener(RenderingFailedEvent.type, (event) => {
 *   if (event.error instanceof InvalidItemMarkupError) {
 *     console.log(`the item cannot be shown: ${event.error.message}`);
 *   }
 * });
 * ```
 */
export class InvalidItemMarkupError extends Error {
  override readonly name = "InvalidItemMarkupError";
}

/**
 * An image a component draws cannot be loaded or decoded: the canvas of a
 * drawing interaction, the drawing its response holds, or the image of a
 * graphic interaction, which no `img` shows where the item renderer shows
 * its fallback content instead. A `RenderingFailedEvent` reports it.
 *
 * @example
 * ```ts
 * import {
 *   RenderingFailedEvent,
 *   UnloadableImageError,
 *   loadLocale,
 * } from "@provatia/player-components";
 *
 * const item = document.createElement("provatia-item");
 * item.locale = await loadLocale(["en"]);
 * item.addEventListener(RenderingFailedEvent.type, (event) => {
 *   if (event.error instanceof UnloadableImageError) {
 *     console.log(`an image of the item cannot be drawn: ${event.error.message}`);
 *   }
 * });
 * ```
 */
export class UnloadableImageError extends Error {
  override readonly name = "UnloadableImageError";
}

/**
 * A portable custom interaction gave a response that cannot be read: its
 * `getResponse` throws, or returns no QTI value, or one over 1 MiB. The
 * response recorded before stays. A `RenderingFailedEvent` reports it.
 */
export class UnreadableResponseError extends Error {
  override readonly name = "UnreadableResponseError";
}

/**
 * A portable custom interaction cannot be constructed: the item view gives
 * it no module, or a module's URL is not an asset URL of the delivery; no
 * location of a module delivered it; its modules register no interaction
 * of its type; or the interaction's getInstance throws. A
 * `RenderingFailedEvent` reports it.
 *
 * @example
 * ```ts
 * import {
 *   InteractionConstructionError,
 *   RenderingFailedEvent,
 *   loadLocale,
 * } from "@provatia/player-components";
 *
 * const item = document.createElement("provatia-item");
 * item.locale = await loadLocale(["en"]);
 * item.addEventListener(RenderingFailedEvent.type, (event) => {
 *   if (event.error instanceof InteractionConstructionError) {
 *     console.log(`an interaction of the item cannot run: ${event.error.message}`);
 *   }
 * });
 * ```
 */
export class InteractionConstructionError extends Error {
  override readonly name = "InteractionConstructionError";
}
