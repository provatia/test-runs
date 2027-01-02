/** The width of `picture`, or of its file where it states a part of its box. */
function ownWidth(picture: HTMLElement): number {
  return picture instanceof HTMLImageElement &&
    picture.getAttribute("width")?.endsWith("%") === true
    ? picture.naturalWidth
    : picture.offsetWidth;
}

/**
 * The width that each box needs for the pictures, videos, and audios of
 * `content` in it to be read, as a length of CSS: the least of a picture, or,
 * where that is less, the greatest of theirs where nothing limits them. `boxOf`
 * names the box of one, such as its cell. By itself the box takes none, since a
 * browser counts the least width of what may shrink with its box as zero.
 */
export function pictureRooms(
  content: Element,
  boxOf: (picture: Element) => HTMLElement | null | undefined,
): ReadonlyMap<HTMLElement, string> {
  const pictures = [
    ...content.querySelectorAll<HTMLImageElement | HTMLMediaElement>(
      "img, audio, video",
    ),
  ];
  // All are written before the first is read, so that the browser lays the
  // content out once.
  for (const { style } of pictures) {
    style.maxWidth = "none";
  }
  const widths = new Map<HTMLElement, number>();
  for (const picture of pictures) {
    const box = boxOf(picture);
    if (box != null) {
      widths.set(box, Math.max(widths.get(box) ?? 0, ownWidth(picture)));
    }
  }
  for (const { style } of pictures) {
    style.maxWidth = "";
  }
  return new Map(
    [...widths].map(([box, width]) => [
      box,
      `min(${String(width)}px, var(--provatia-component-picture-min-inline-size) / var(--provatia-component-item-zoom))`,
    ]),
  );
}

/**
 * Does `act` once each picture, video, or audio that `host` holds has loaded,
 * by when it has its width.
 */
export function onPictureLoaded(host: HTMLElement, act: () => void): void {
  for (const loaded of ["load", "loadedmetadata"]) {
    // Neither event bubbles.
    host.addEventListener(loaded, act, { capture: true });
  }
}
