/**
 * Asking again for the files of content on screen: those that failed to load,
 * and those whose asset URLs the kernel renewed the grant of.
 */
import { ASSET_GRANT } from "./content-changes.js";

/** Gives the asset URLs of `element` the grant of `granted`, an asset URL. */
function renewUrls(element: Element, granted: string): void {
  for (const { name, value } of [...element.attributes]) {
    const renewed = value.replaceAll(ASSET_GRANT, granted);
    if (renewed !== value) {
      element.setAttribute(name, renewed);
    }
  }
}

/** The images of `root` that have not loaded, or failed to. */
function imagesToLoad(root: ParentNode): HTMLImageElement[] {
  return [...root.querySelectorAll("img")].filter(
    (image) => !image.complete || image.naturalWidth === 0,
  );
}

/** Asks again for each image of `root` that failed to load. */
export function loadImagesAgain(root: ParentNode): void {
  for (const image of imagesToLoad(root).filter(({ complete }) => complete)) {
    // Set again, the address is asked for again.
    image.setAttribute("src", image.getAttribute("src") ?? "");
  }
}

/**
 * Gives what `root` shows and has still to load the grant of the asset URLs
 * that `content`, newly given, holds: an image that has not loaded, media that
 * does not play, at the place it has reached, and a file to download. What has
 * loaded stays, and media that plays takes the next grant.
 */
export function renewAssets(root: ParentNode, content: unknown): void {
  const granted = JSON.stringify(content).match(ASSET_GRANT)?.[0];
  if (granted === undefined) {
    return;
  }
  for (const image of imagesToLoad(root)) {
    const picture = image.closest("picture");
    for (const source of picture?.querySelectorAll("source") ?? []) {
      renewUrls(source, granted);
    }
    renewUrls(image, granted);
  }
  for (const media of root.querySelectorAll<HTMLMediaElement>("audio, video")) {
    if (media.paused) {
      const reached = media.currentTime;
      // Loaded anew, media that has begun would start by itself again.
      media.autoplay &&= reached === 0;
      for (const element of [media, ...media.querySelectorAll("*")]) {
        renewUrls(element, granted);
      }
      media.load();
      media.currentTime = reached;
    }
  }
  for (const control of root.querySelectorAll("[data-download]")) {
    renewUrls(control, granted);
  }
}
