/**
 * Asking again for the files of content on screen: those that failed to load,
 * and those whose asset URLs the kernel renewed.
 */
import type { InteractionComponent } from "../interactions/renderer.js";
import { hasFailed, loadAnew } from "./play-media.js";

/**
 * An asset URL of the kernel, with what follows its grant, which names the
 * same file once the grant is renewed. It ends alike in an attribute, in JSON,
 * and in a `srcset`, since the kernel percent-encodes all but the unreserved
 * characters of RFC 3986 and `/`.
 */
const ASSET_URL = /\/v1\/assets\/[^/"\s]+\/([\w.~%/-]+)/g;

/** Asset URLs, by what follows the grant of each. */
type AssetUrls = ReadonlyMap<string, string>;

/** The asset URLs `content` holds. */
function assetUrlsIn(content: unknown): AssetUrls {
  return new Map(
    Array.from(
      JSON.stringify(content).matchAll(ASSET_URL),
      ([url, file = ""]) => [file, url] as const,
    ),
  );
}

/**
 * Gives `element` the asset URLs of its files among `urls`, and says whether
 * one had another.
 */
function renewUrls(element: Element, urls: AssetUrls): boolean {
  let isRenewed = false;
  for (const { name, value } of [...element.attributes]) {
    const renewed = value.replaceAll(
      ASSET_URL,
      (url, file: string) => urls.get(file) ?? url,
    );
    if (renewed !== value) {
      element.setAttribute(name, renewed);
      isRenewed = true;
    }
  }
  return isRenewed;
}

/** Does the same for `element` and all it holds. */
function renewAllUrls(element: Element, urls: AssetUrls): boolean {
  return [element, ...element.querySelectorAll("*")]
    .map((holding) => renewUrls(holding, urls))
    .includes(true);
}

/** The images of `root` that have not loaded, or failed to. */
function imagesToLoad(root: ParentNode): HTMLImageElement[] {
  return [...root.querySelectorAll("img")].filter(
    (image) => !image.complete || image.naturalWidth === 0,
  );
}

/** The audio and the videos of `root`. */
function mediaOf(root: ParentNode): HTMLMediaElement[] {
  return [...root.querySelectorAll<HTMLMediaElement>("audio, video")];
}

/**
 * Asks again for each image, audio, video, and text track of `root` that
 * failed to load.
 */
export function loadFilesAgain(root: ParentNode): void {
  for (const image of imagesToLoad(root).filter(({ complete }) => complete)) {
    // Set again, the address is asked for again.
    image.setAttribute("src", image.getAttribute("src") ?? "");
  }
  for (const media of mediaOf(root).filter(hasFailed)) {
    loadAnew(media);
  }
  for (const track of root.querySelectorAll("track")) {
    if (track.readyState === HTMLTrackElement.ERROR) {
      // A browser asks again only for another address: a fragment makes one,
      // and is not sent.
      const url = new URL(track.src);
      url.hash = url.hash === "" ? "again" : "";
      track.src = url.href;
    }
  }
}

/**
 * Gives what `root` shows and has still to load the asset URLs that `content`,
 * newly given, holds: an image that has not loaded, media that does not play,
 * at the place it has reached, a file to download, and what the component of an
 * interaction renders once its code has loaded. What has loaded stays, and
 * media that plays takes the next URL.
 */
export function renewAssets(root: ParentNode, content: unknown): void {
  const urls = assetUrlsIn(content);
  for (const image of imagesToLoad(root)) {
    const picture = image.closest("picture");
    for (const source of picture?.querySelectorAll("source") ?? []) {
      renewUrls(source, urls);
    }
    renewUrls(image, urls);
  }
  for (const media of mediaOf(root)) {
    if (
      (media.paused || hasFailed(media)) &&
      // What plays once and has ended is not played again.
      (media.controls || !media.ended) &&
      renewAllUrls(media, urls)
    ) {
      loadAnew(media);
    }
  }
  for (const control of root.querySelectorAll("[data-download]")) {
    renewUrls(control, urls);
  }
  for (const { interaction } of root.querySelectorAll<InteractionComponent>(
    "[data-response-identifier]",
  )) {
    renewAllUrls(interaction, urls);
  }
}
