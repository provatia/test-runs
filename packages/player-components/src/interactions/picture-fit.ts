/**
 * The part of its box that a picture is drawn in where a stylesheet of the
 * content fits it into a box of another shape (CSS Images Module Level 3,
 * sections 5.5 and 5.6).
 */

/**
 * The box in the viewport that the file of `image` is drawn in by its
 * `object-fit` and its `object-position`, within `box` or past it, where the box
 * cuts it off.
 */
export function drawnIn(box: DOMRect, image: HTMLImageElement): DOMRect {
  const { naturalWidth, naturalHeight } = image;
  const { objectFit, objectPosition } = getComputedStyle(image);
  // `zoom` magnifies the box, and not the lengths that the style gives.
  const zoom = image.getBoundingClientRect().width / image.offsetWidth;
  const across = box.width / naturalWidth;
  const down = box.height / naturalHeight;
  const contained = Math.min(across, down);
  const scale = {
    contain: contained,
    cover: Math.max(across, down),
    none: zoom,
    "scale-down": Math.min(contained, zoom),
  }[objectFit];
  // An image that is not there has no size of its own.
  if (scale === undefined || !Number.isFinite(across + down)) {
    return box;
  }
  const width = naturalWidth * scale;
  const height = naturalHeight * scale;
  /** How far `position`, such as `50%` or `calc(100% - 10px)`, moves it. */
  const offset = (position: string | undefined, free: number) =>
    [...(position ?? "").matchAll(/(-?) ?([\d.]+)(%|px)/g)].reduce(
      (sum, [, sign = "", length = "", unit]) =>
        sum + Number(sign + length) * (unit === "%" ? free / 100 : zoom),
      0,
    );
  const [x, y] = objectPosition.match(/calc\([^)]*\)|\S+/g) ?? [];
  return new DOMRect(
    box.x + offset(x, box.width - width),
    box.y + offset(y, box.height - height),
    width,
    height,
  );
}
