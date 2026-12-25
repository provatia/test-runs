/**
 * Asking again for the files of content on screen: those that failed to load,
 * and those whose asset URLs the kernel renewed the grant of.
 */
import type { InteractionComponent } from "../interactions/renderer.js";
import { ASSET_GRANT } from "./content-changes.js";
import { hasFailed } from "./play-media.js";

/**
 * Gives the asset URLs of `element` the grant of `granted`, an asset URL, and
 * says whether one had another.
 */
function renewUrls(element: Element, granted: string): boolean {
  let isRenewed = false;
  for (const { name, value } of [...element.attributes]) {
    const renewed = value.replaceAll(ASSET_GRANT, granted);
    if (renewed !== value) {
      element.setAttribute(name, renewed);
      isRenewed = true;
    }
  }
  return isRenewed;
}

/** Does the same for `element` and all it holds. */
function renewAllUrls(element: Element, granted: string): boolean {
  return [element, ...element.querySelectorAll("*")]
    .map((holding) => renewUrls(holding, granted))
    .includes(true);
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
 * does not play, at the place it has reached, a file to download, and what the
 * component of an interaction renders once its code has loaded. What has loaded
 * stays, and media that plays takes the next grant.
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
    const reached = media.currentTime;
    if (
      (media.paused || hasFailed(media)) &&
      // What plays once and has ended is not played again.
      (media.controls || !media.ended) &&
      renewAllUrls(media, granted)
    ) {
      // Loaded anew, media that has begun would start by itself again.
      media.autoplay &&= reached === 0;
      media.load();
      media.currentTime = reached;
    }
  }
  for (const control of root.querySelectorAll("[data-download]")) {
    renewUrls(control, granted);
  }
  for (const { interaction } of root.querySelectorAll<InteractionComponent>(
    "[data-response-identifier]",
  )) {
    renewAllUrls(interaction, granted);
  }
}
