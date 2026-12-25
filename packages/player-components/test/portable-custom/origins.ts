/**
 * The origins the stand-ins of `stand-ins.ts` answer for, and the URLs of
 * the files the kernel's stand-in serves, for the tests in the browser and
 * the commands in Node.js alike.
 */

/** The kernel's origin. */
export const KERNEL_ORIGIN = "https://kernel.test";

/** An origin unrelated to the kernel and the page. */
export const UNRELATED_ORIGIN = "https://cdn.example";

/**
 * The asset prefix of the delivery the kernel's stand-in serves the assets
 * of: `/v1/assets/<grant>/`, the grant naming its tenant, its delivery, its
 * validity window, and its signature.
 */
const GRANT_PATH =
  "/v1/assets/ten_01m92pkxq2ebc9va3d6mefk9v4.dlv_01m92q79rwft48nwwxbdjt2j29.29634612.4f9d1c0b7a6e3d2f8b5c4a1e0d9f8c7b6a5e4d3c2b1a0f9e8d7c6b5a4f3e2d1c/";

/**
 * The path of the root of the assets of the package `content/portable/`,
 * as an asset URL names it: the asset prefix, then the root.
 */
export const ASSETS_PATH = `${GRANT_PATH}rot_01m92px12qfcma3avvey6jgs5a/`;

/**
 * The path of the root that holds the conformance suite's fixtures,
 * `conformance/fixtures/`, each at its identifier, whose modules the
 * driver of the rendering fixtures loads.
 */
export const FIXTURES_PATH = `${GRANT_PATH}fixtures/`;

/**
 * The path below which the kernel's stand-in answers no request, as a
 * location that sends nothing: an asset path of the delivery that names no
 * file of the package.
 */
export const UNANSWERED_PATH = `${ASSETS_PATH}unanswered/`;

/** The URL of the package's file at `path`, as the kernel serves it. */
export function assetUrl(path: string): string {
  return `${KERNEL_ORIGIN}${ASSETS_PATH}${path}`;
}
