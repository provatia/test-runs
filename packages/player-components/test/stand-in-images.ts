/** Images that load in place of the content's, whose files no test serves. */
import { nextEvent } from "@provatia/browser-testing/events";

import { placeInteraction, type Placement } from "./placed-item.ts";

/** The size of an image, in its own units. */
interface ImageSize {
  readonly width: number;
  readonly height: number;
}

/** An SVG image of `size`, as a data URL, which loads without a network. */
function imageOf({ width, height }: ImageSize): string {
  const [w, h] = [String(width), String(height)];
  return `data:image/svg+xml,${encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}"><rect width="${w}" height="${h}" fill="#b5502c"/></svg>`,
  )}`;
}

/** The size `image` declares by its `width` and `height`, if both. */
function declaredSize(image: HTMLImageElement): ImageSize | undefined {
  const width = image.getAttribute("width");
  const height = image.getAttribute("height");
  return width === null || height === null
    ? undefined
    : { width: Number(width), height: Number(height) };
}

/**
 * Gives each image `component` holds a file of the size it declares, or, for
 * one that declares none, of the size `naturalSizes` gives the path of its URL,
 * and resolves once each has loaded and decoded and the component has updated;
 * throws where it holds no image. A content image's URL names a kernel no test
 * serves, and an image that fails to load shows its alternative text, which
 * resizes its box while a test points into it.
 */
export async function standInImages(
  component: HTMLElement & { readonly updateComplete: Promise<unknown> },
  naturalSizes: Readonly<Record<string, ImageSize>> = {},
): Promise<void> {
  const images = [...component.querySelectorAll("img")];
  if (images.length === 0) {
    throw new Error(`${component.localName} holds no image to stand in for`);
  }
  await Promise.all(
    images.map((image) => {
      const size =
        declaredSize(image) ?? naturalSizes[new URL(image.src).pathname];
      if (size === undefined) {
        throw new Error(`the test gives no size for the image ${image.src}`);
      }
      const loaded = nextEvent(image, "load");
      image.src = imageOf(size);
      return Promise.all([loaded, image.decode()]);
    }),
  );
  await component.updateComplete;
}

/**
 * The interaction of `markup`, whose component is `tagName`, placed as
 * `shown` asks with its images stood in for, and its hotspots, which the
 * returned `hotspot` finds by identifier.
 */
export async function placeHotspots<
  Tag extends
    | "provatia-graphic-associate-interaction"
    | "provatia-graphic-order-interaction"
    | "provatia-hotspot-interaction",
>(markup: string, tagName: Tag, shown?: Placement) {
  const placed = await placeInteraction(markup, tagName, shown);
  await standInImages(placed.component);
  const hotspot = (identifier: string) => {
    const found = placed.component.shadowRoot?.querySelector<SVGElement>(
      `[data-choice-identifier="${identifier}"]`,
    );
    if (!found) {
      throw new Error(`the interaction draws no hotspot ${identifier}`);
    }
    return found;
  };
  return { ...placed, hotspot };
}
