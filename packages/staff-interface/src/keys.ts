/**
 * Keys that do what a button of the screen does, each shown on it. A key is
 * the screen's while no text is typed, and the staff member may turn all of
 * them off, as one who speaks to their computer needs (WCAG 2.2 success
 * criterion 2.1.4).
 */
import { useLayoutEffect, useSyncExternalStore } from "react";

import { useStableCallback } from "./components/index.ts";
import { listenTo } from "./window-events.ts";

/** Where the browser keeps that the keys are off. */
const KEPT = "provatia-keys-off";

/** The event a change of it dispatches on the window. */
const CHANGED = "provatia-keys-changed";

/**
 * What takes the keys itself: a text that may be typed in, a choice, or what
 * is open over the screen.
 */
const TYPED =
  ":is(input, textarea):not([readonly]), select, [contenteditable], [popover], dialog";

/** What the Enter key presses itself. */
const PRESSED = "a, button, summary";

/** Whether the keys are on. */
function areOn(): boolean {
  try {
    return localStorage.getItem(KEPT) === null;
  } catch {
    // A browser that keeps nothing for the page leaves them on.
    return true;
  }
}

/** Calls `listener` when they are turned on or off; returns its removal. */
function subscribe(listener: () => void): () => void {
  return listenTo([CHANGED, "storage"], listener);
}

/** Whether the keys are on, and what turns them on or off. */
export function useKeysSetting(): readonly [boolean, (isOn: boolean) => void] {
  return [
    useSyncExternalStore(subscribe, areOn),
    (isOn) => {
      if (isOn) {
        localStorage.removeItem(KEPT);
      } else {
        localStorage.setItem(KEPT, "");
      }
      window.dispatchEvent(new Event(CHANGED));
    },
  ];
}

/**
 * Calls `press` with each key pressed on the screen, as `KeyboardEvent.key`
 * names it, while the keys are on: one it answers `true` to is taken from
 * the browser. Returns whether they are on, and so shown on the buttons.
 */
export function useKeys(press: (key: string) => boolean): boolean {
  const [isOn] = useKeysSetting();
  const pressed = useStableCallback((event: KeyboardEvent) => {
    const [target] = event.composedPath();
    const isElsewhere =
      event.altKey ||
      event.ctrlKey ||
      event.metaKey ||
      event.repeat ||
      (target instanceof Element &&
        (target.closest(TYPED) !== null ||
          (event.key === "Enter" && target.closest(PRESSED) !== null)));
    if (!isElsewhere && press(event.key)) {
      event.preventDefault();
    }
  });
  useLayoutEffect(() => {
    if (!isOn) {
      return undefined;
    }
    window.addEventListener("keydown", pressed);
    return () => {
      window.removeEventListener("keydown", pressed);
    };
  }, [isOn, pressed]);
  return isOn;
}
