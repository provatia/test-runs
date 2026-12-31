import type { RenderContext } from "../content/registry.js";
import { declaredLengths } from "./graphic.js";

/**
 * What `context` renders of `image`, in the shape of the size it declares, as a
 * page of HTML without a stylesheet shows it: a drawing of another shape then
 * stands in the middle of it, where its author placed the coordinates on it.
 */
export function renderedImage(
  image: Element,
  context: RenderContext,
): Node | undefined {
  const rendered = context.renderElement(image);
  const { width, height } = declaredLengths(image);
  if (
    rendered instanceof Element &&
    width !== undefined &&
    height !== undefined
  ) {
    const shown =
      rendered instanceof HTMLImageElement
        ? rendered
        : rendered.querySelector("img");
    shown?.style.setProperty(
      "aspect-ratio",
      `${String(width)} / ${String(height)}`,
    );
  }
  return rendered;
}
