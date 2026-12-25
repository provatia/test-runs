import { loadedUrl } from "./html-subset.js";

/**
 * The stylesheets a QTI document declares, as `link` elements to place
 * where they apply, in the shadow root that holds the document's content.
 */
interface ContentStylesheets {
  readonly links: readonly HTMLLinkElement[];
  /**
   * Settles once each link, placed in a document, has loaded its stylesheet
   * or failed to; content is shown without a stylesheet that fails, as it
   * is without an image that fails.
   */
  readonly applied: Promise<void>;
}

/**
 * The link to the stylesheet that `stylesheet`, a `qti-stylesheet`
 * element, declares, its URL resolved against `base`, which applies to
 * the media its `media` describes; none for a stylesheet whose URL
 * {@link loadedUrl} refuses. Its `title` is not carried over, since HTML
 * would make a titled stylesheet one of a set of alternatives, which QTI
 * does not, nor its `type`: a browser applies a stylesheet that its
 * server sends as `text/css`, whatever the link declares.
 */
function linkTo(stylesheet: Element, base: URL): HTMLLinkElement | undefined {
  const href = loadedUrl(stylesheet.getAttribute("href") ?? "", base);
  if (href === undefined) {
    return undefined;
  }
  const link = document.createElement("link");
  link.rel = "stylesheet";
  link.href = href;
  link.media = stylesheet.getAttribute("media") ?? "";
  return link;
}

/**
 * The stylesheets that each of `holders`, such as an item and then a feedback
 * it holds, declares in its `qti-stylesheet` children, in that order, as
 * {@link linkTo} links each.
 */
export function contentStylesheets(
  holders: readonly (Element | undefined)[],
  base: URL,
): ContentStylesheets {
  const links = holders
    .flatMap((holder) => [...(holder?.children ?? [])])
    .filter((child) => child.localName === "qti-stylesheet")
    .map((stylesheet) => linkTo(stylesheet, base))
    .filter((link) => link !== undefined);
  return {
    links,
    applied: Promise.all(
      links.map(
        (link) =>
          new Promise<void>((settle) => {
            link.onload = link.onerror = () => {
              settle();
            };
          }),
      ),
    ).then(() => undefined),
  };
}
