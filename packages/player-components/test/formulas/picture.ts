/** What a page shows, read from a picture of it. */
import { page } from "vitest/browser";

/** A picture of a part of the page. */
export interface Picture {
  readonly width: number;
  readonly height: number;
  /** How many of its pixels a pixel of CSS takes. */
  readonly scale: number;
  /**
   * Whether it has ink in the area. The tip of a sign covers its pixels in
   * part, and how dark they are is the system's choice, so whatever is not
   * white is ink.
   */
  readonly hasInk: (
    left: number,
    top: number,
    right: number,
    bottom: number,
  ) => boolean;
}

/** Takes a picture of `element`, black on white. */
export async function pictureOf(element: Element): Promise<Picture> {
  const base64 = await page.screenshot({ element, save: false });
  const picture = await createImageBitmap(
    new Blob([Uint8Array.from(atob(base64), (byte) => byte.charCodeAt(0))]),
  );
  const { width, height } = picture;
  const context = new OffscreenCanvas(width, height).getContext("2d");
  if (context === null) {
    throw new Error("the browser draws no picture");
  }
  context.drawImage(picture, 0, 0);
  return {
    width,
    height,
    scale: width / element.getBoundingClientRect().width,
    hasInk: (left, top, right, bottom) =>
      context
        .getImageData(left, top, right - left, bottom - top)
        .data.some((value) => value < 255),
  };
}
