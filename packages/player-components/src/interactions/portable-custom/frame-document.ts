/**
 * The document of the frame a portable custom interaction runs in, and the
 * content security policy that limits what it loads to the kernel's asset
 * route.
 */
import { LANGUAGE_FONTS } from "../../content/language-fonts.js";
import { InteractionConstructionError } from "../../errors.js";
import { FRAME_SCRIPT, FRAME_SCRIPT_HASH } from "./built-frame-scripts.js";

/** Where the kernel serves a module. */
interface ModuleLocation {
  /** The kernel's asset route, `<origin>/v1/assets/`. */
  readonly route: string;
  /**
   * What the URL holds before the module's path in its package,
   * `<route><grant>/<asset>/`: the path of each file that the module loads
   * follows it too.
   */
  readonly root: string;
}

/**
 * The path of a module's URL, `/v1/assets/<grant>/<asset>/<path>`
 * (`docs/kernel-api/assets.md`), up to the module's own.
 */
const MODULE_ROOT = /^\/v1\/assets\/[^/]+\/[^/]+\//;

/**
 * Where the kernel serves the module at `url`. Throws an
 * `InteractionConstructionError` for a URL of another form than a module's.
 */
export function moduleLocation(url: URL): ModuleLocation {
  const root = MODULE_ROOT.exec(url.pathname)?.[0];
  if (root === undefined) {
    throw new InteractionConstructionError(
      `${url.href} is not the URL of a module`,
    );
  }
  return {
    route: `${url.origin}/v1/assets/`,
    root: `${url.origin}${root}`,
  };
}

/**
 * The content security policy of a frame: its inline script, by its hash,
 * and scripts, styles, media, fonts, and data requests from the kernel's asset
 * route `route` alone, so that a module requests nothing from another origin,
 * nor anything of the kernel's but assets; and nothing else is loaded. A
 * style, an image, media, or a font may also be inline, which requests
 * nothing.
 */
function contentSecurityPolicy(route: string): string {
  return [
    "default-src 'none'",
    `script-src ${FRAME_SCRIPT_HASH} ${route}`,
    `style-src 'unsafe-inline' ${route}`,
    `img-src ${route} data: blob:`,
    `media-src ${route} data: blob:`,
    `font-src ${route} data:`,
    `connect-src ${route}`,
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
 * and assets the kernel's asset route `route` serves, written as `writing`
 * states, given as the frame's `srcdoc`: its content security policy; the
 * kernel's base URL `base`, against which a path-absolute asset URL of the
 * content resolves, as it does in the page; and RequireJS and the bootstrap
 * inline, which their hash lets run.
 */
export function frameDocument(
  route: string,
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
    `<meta http-equiv="Content-Security-Policy" content="${contentSecurityPolicy(route)}">`,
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
