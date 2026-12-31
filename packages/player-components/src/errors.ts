/**
 * A component was given QTI markup it cannot show: XML that is not well formed;
 * a document other than the item, stimulus, rubric block, test feedback, or
 * catalog card it shows; or a response declaration without a cardinality, or
 * with a cardinality or base type QTI does not define. A `RenderingFailedEvent`
 * reports it.
 */
export class InvalidItemMarkupError extends Error {
  override readonly name = "InvalidItemMarkupError";
}

/**
 * An image a component draws cannot be loaded or decoded: the canvas of a
 * drawing interaction, the drawing its response holds, or the image of a
 * graphic interaction, which no `img` shows where the item renderer shows
 * its fallback content instead. A `RenderingFailedEvent` reports it.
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
 * A portable custom interaction cannot be constructed, or does not say that it
 * is: the item view gives it no module, or its first at a URL that is not the
 * kernel's of a module; no location of a module delivered it; its modules
 * register no interaction of its type; the interaction's getInstance throws; or
 * it has not called onready in time. A `RenderingFailedEvent` reports it.
 */
export class InteractionConstructionError extends Error {
  override readonly name = "InteractionConstructionError";
}
