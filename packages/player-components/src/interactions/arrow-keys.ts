import { isShortcut } from "./activation.js";

/**
 * The radio button of `radios` that the arrow key `event` leads to from
 * `radio`, on from the last to the first; `undefined` for any other key. The
 * arrows to the sides go the way the text runs, as those of Chromium and
 * Firefox do among radio buttons of their own. The page does not scroll by the
 * key.
 */
export function arrowed<T>(
  event: KeyboardEvent,
  radios: readonly T[],
  radio: T,
): T | undefined {
  const { direction } = getComputedStyle(event.currentTarget as Element);
  const onward = direction === "rtl" ? -1 : 1;
  const step = isShortcut(event)
    ? undefined
    : {
        ArrowDown: 1,
        ArrowRight: onward,
        ArrowUp: -1,
        ArrowLeft: -onward,
      }[event.key];
  if (step === undefined) {
    return undefined;
  }
  event.preventDefault();
  return radios.at((radios.indexOf(radio) + step) % radios.length);
}
