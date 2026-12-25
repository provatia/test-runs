/** Whether the key `event` is a shortcut of the browser or of the system. */
export function isShortcut(event: KeyboardEvent): boolean {
  return event.ctrlKey || event.altKey || event.metaKey;
}

/**
 * Whether the key `event` activates the control it is pressed on, as the
 * space bar and Enter activate a button: once, however long the key is held,
 * as by a hand that trembles. Its default action, such as a scroll of the
 * page, is prevented.
 */
export function activates(event: KeyboardEvent): boolean {
  if ((event.key !== " " && event.key !== "Enter") || isShortcut(event)) {
    return false;
  }
  event.preventDefault();
  return !event.repeat;
}

/**
 * The radio button of `radios` that the arrow key `event` leads to from
 * `radio`, on from the last to the first; `undefined` for any other key. The
 * page does not scroll by the key.
 */
export function arrowed<T>(
  event: KeyboardEvent,
  radios: readonly T[],
  radio: T,
): T | undefined {
  const step = isShortcut(event)
    ? undefined
    : { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[event.key];
  if (step === undefined) {
    return undefined;
  }
  event.preventDefault();
  return radios.at((radios.indexOf(radio) + step) % radios.length);
}
