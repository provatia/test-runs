/**
 * The document of the frame a portable custom interaction runs in, and the
 * content security policy that limits what it loads to the delivery's
 * assets.
 */
import { LANGUAGE_FONTS } from "../../content/language-fonts.js";
import { InteractionConstructionError } from "../../errors.js";
import { FRAME_SCRIPT, FRAME_SCRIPT_HASH } from "./built-frame-scripts.js";

/** Where an asset URL places its asset. */
interface AssetLocation {
  /**
   * The delivery's asset prefix, `<origin>/v1/assets/<grant>/`, below which
   * every asset of the delivery lies.
   */
  readonly prefix: string;
  /** The root of the asset, `<prefix><root>/`, which holds its package. */
  readonly root: string;
}

/**
 * A segment of an asset URL that names a grant or a root, which the kernel
 * writes in characters a URL leaves unreserved (RFC 3986, section 2.3), so
 * that it reads the same in the content security policy.
 */
const UNRESERVED_SEGMENT = /^[0-9A-Za-z._~-]+$/;

/**
 * Where the asset URL `url` places its asset, read from the form
 * `/v1/assets/<grant>/<root>/<path>` that `docs/kernel-api/assets.md` gives
 * every asset URL. Throws an `InteractionConstructionError` for a URL of
 * another form.
 */
export function assetLocation(url: URL): AssetLocation {
  const segments = url.pathname.split("/");
  const [empty, version, assets, grant = "", root = ""] = segments;
  if (
    segments.length < 6 ||
    empty !== "" ||
    version !== "v1" ||
    assets !== "assets" ||
    !UNRESERVED_SEGMENT.test(grant) ||
    !UNRESERVED_SEGMENT.test(root)
  ) {
    throw new InteractionConstructionError(`${url.href} is not an asset URL`);
  }
  const prefix = `${url.origin}/v1/assets/${grant}/`;
  return { prefix, root: `${prefix}${root}/` };
}

/**
 * The content security policy of a frame: its inline script, by its hash,
 * and scripts, styles, media, fonts, and data requests from the delivery's
 * asset prefix `prefix` alone, so that a module requests nothing
 * from another origin, nor anything of the kernel's but the delivery's
 * assets; and nothing else is loaded. A style, an image, media, or a font
 * may also be inline, which requests nothing.
 */
function contentSecurityPolicy(prefix: string): string {
  return [
    "default-src 'none'",
    `script-src ${FRAME_SCRIPT_HASH} ${prefix}`,
    `style-src 'unsafe-inline' ${prefix}`,
    `img-src ${prefix} data: blob:`,
    `media-src ${prefix} data: blob:`,
    `font-src ${prefix} data:`,
    `connect-src ${prefix}`,
  ].join("; ");
}

/** What the frame's document is written in. */
export interface Writing {
  /** Its language, a BCP 47 language tag, where content or the page states one. */
  readonly language: string | undefined;
  /** Its direction, `ltr` or `rtl`, as a browser computes it. */
  readonly direction: string;
}

/**
 * `text` as the value of an attribute in double quotes, in which `&` and
 * `"` are escaped.
 */
function attributeValue(text: string): string {
  return text.replaceAll("&", "&amp;").replaceAll('"', "&quot;");
}

/**
 * The document of the frame of a portable custom interaction whose modules
 * and assets lie below the delivery's asset prefix `prefix`, written as
 * `writing` states, given as the frame's `srcdoc`: its content security
 * policy; the kernel's base URL `base`, against which a path-absolute
 * asset URL of the content resolves, as it does in the page; and
 * RequireJS and the bootstrap inline, which their hash lets run.
 */
export function frameDocument(
  prefix: string,
  base: URL,
  writing: Writing,
): string {
  const language =
    writing.language === undefined
      ? ""
      : ` lang="${attributeValue(writing.language)}"`;
  return [
    "<!doctype html>",
    `<html${language} dir="${writing.direction}">`,
    '<meta charset="utf-8">',
    `<meta http-equiv="Content-Security-Policy" content="${contentSecurityPolicy(prefix)}">`,
    `<base href="${attributeValue(base.href)}">`,
    // The frame takes the height of its content, so that it shows no
    // vertical scroll bar of its own, and the content starts at its edge;
    // content wider than the frame scrolls across. Its text and surface
    // take the theme's tokens the page passes in.
    "<style>:where(html) { overflow-y: hidden; background: var(--provatia-semantic-color-surface-default); color: var(--provatia-semantic-color-text-default); font-family: var(--provatia-semantic-font-family-body); line-height: var(--provatia-semantic-font-line-height-body); } body { margin: 0; }",
    `${LANGUAGE_FONTS.cssText}</style>`,
    `<script>${FRAME_SCRIPT}</script>`,
  ].join("\n");
}
