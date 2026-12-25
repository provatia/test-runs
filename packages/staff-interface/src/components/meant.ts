/**
 * Tells a press of a pointer that is meant for what it falls on from one that
 * was meant for what stood there a moment before, wherever the page has not
 * moved the focus: `moveFocus` of `@provatia/tokens/presses` does so there.
 */
import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";

/**
 * Whether `press`, a click, is meant for what has stood where it is since the
 * time `since`, in milliseconds of the epoch. The click of a key, which counts
 * no press of a pointer, is: it falls where the focus is, wherever that stands.
 */
export function isMeant(
  { detail }: Pick<MouseEvent, "detail">,
  since: number,
): boolean {
  return detail === 0 || Date.now() - since > DOUBLE_CLICK_MILLISECONDS;
}
