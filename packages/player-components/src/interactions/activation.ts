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
