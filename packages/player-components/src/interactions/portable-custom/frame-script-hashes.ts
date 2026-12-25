/**
 * The hashes of what the frame of a portable custom interaction runs
 * inline, which a host page's content security policy allows: a
 * module of its own, `@provatia/player-components/frame-script-hashes`, which
 * needs no DOM, so that a host writes its policy where it serves its page.
 */
import { FRAME_SCRIPT_HASH } from "./built-frame-scripts.js";

/**
 * The source expressions of a content security policy that allow what the
 * frame of a portable custom interaction runs inline, RequireJS with the
 * bootstrap, by its SHA-256 hash, as `'sha256-<base64>'`, computed when the
 * package is built from the bytes it inlines. The frame
 * is a `srcdoc` document, which keeps the policy of the page around it as
 * well as its own (HTML, "determine navigation params policy container"),
 * so a host page whose policy limits scripts adds these to its
 * `script-src`, with the kernel's asset route, as the player guide states.
 *
 * @example
 * ```ts
 * import {
 *   FRAME_SCRIPT_HASHES,
 * } from "@provatia/player-components/frame-script-hashes";
 *
 * const kernel = "https://kernel.example";
 * const policy = `script-src 'self' ${FRAME_SCRIPT_HASHES.join(" ")} ${kernel}/v1/assets/`;
 * console.log(policy);
 * ```
 */
export const FRAME_SCRIPT_HASHES: readonly string[] = [FRAME_SCRIPT_HASH];
