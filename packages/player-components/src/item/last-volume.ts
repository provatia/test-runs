/**
 * The volume the candidate set last, from 0 to 1, at which each media shown
 * after it starts, in the device check and in the test: the page holds it,
 * for all that shows media in it, until the page is loaded again.
 */
let last = 1;

/** The volume the candidate set last, or the whole where none is set. */
export function lastVolume(): number {
  return last;
}

/** Holds `volume`, from 0 to 1, as the last. */
export function keepVolume(volume: number): void {
  last = volume;
}

/**
 * Has the next media start at the whole volume, as a page does before
 * another candidate may use it, who would otherwise hear nothing at the 0%
 * of the one before.
 *
 * @example
 * ```ts
 * import { forgetVolume } from "@provatia/player-components/last-volume";
 *
 * forgetVolume();
 * ```
 */
export function forgetVolume(): void {
  last = 1;
}
