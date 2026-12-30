/**
 * The origins the stand-ins of `stand-ins.ts` answer for, and the URLs of
 * the files the kernel's stand-in serves, for the tests in the browser and
 * the commands in Node.js alike.
 */

/** The kernel's origin. */
export const KERNEL_ORIGIN = "https://kernel.test";

/** An origin unrelated to the kernel and the page. */
export const UNRELATED_ORIGIN = "https://cdn.example";

/** The kernel's asset route, with the tenant, delivery, and hour of a grant. */
const GRANTS_PATH =
  "/v1/assets/ten_01m92pkxq2ebc9va3d6mefk9v4.dlv_01m92q79rwft48nwwxbdjt2j29.493910.";

/**
 * What the URL of a module of the package `content/portable/` holds before
 * the module's path, `/v1/assets/<grant>/<asset>/`: the path of each file
 * that the module loads follows it too.
 */
export const ASSETS_PATH = `${GRANTS_PATH}4f9d1c0b7a6e3d2f8b5c4a1e0d9f8c7b6a5e4d3c2b1a0f9e8d7c6b5a4f3e2d1c/ast_7wjy0e1sq28vz9m4t6b3c5d8fh/`;

/**
 * The same of another asset of the package, whose grant has a signature of
 * its own.
 */
export const OTHER_ASSET_PATH = `${GRANTS_PATH}9b1e5f7c3d2a8064f1c9e7b5a3d1f08642ce9a7b5c3d1e0f2a4c6e8b0d1f3a5c/ast_2k9d4r7tq18wx5n3v6c0b8g1hm/`;

/**
 * What the URL of a module of the conformance suite's fixtures holds before
 * the module's path in `conformance/fixtures/`, which the driver of the
 * rendering fixtures loads.
 */
export const FIXTURES_PATH = `${GRANTS_PATH}c3d5e7f9a1b2c4d6e8f0a2b4c6d8e0f1a3b5c7d9e1f2a4b6c8d0e2f3a5b7c9d1/ast_5m3n7p9q1r8s4t6v0w2x5y7z9a/`;

/**
 * The path below which the kernel's stand-in answers no request, as a
 * location that sends nothing.
 */
export const UNANSWERED_PATH = `${ASSETS_PATH}unanswered/`;

/** The URL of the package's file at `path`, as the kernel serves it. */
export function assetUrl(path: string): string {
  return `${KERNEL_ORIGIN}${ASSETS_PATH}${path}`;
}
