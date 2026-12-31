/**
 * What stays with an entry of the browser's history while the page is loaded,
 * so that a screen is as it was left when a staff member goes back to it: by
 * the browser's button, or by the link of a screen that was opened from it.
 * Any other way to the screen is a new entry, with nothing kept. The browser
 * is given a number of the entry alone, since what is sought may be a name.
 */
import { useEffect, useRef, useState } from "react";

/** What each entry keeps by name, by the number that is its state. */
const entries = new Map<unknown, Readonly<Record<string, unknown>>>();

/** The number given last, higher than any that the page gave as it was loaded before. */
let last = Date.now();

/** The staff member whose screens the entries are. */
let shownTo: string | undefined;

/** Has the entries keep the screens of the staff member `id`, and of nobody else. */
export function keepScreensOf(id: string): void {
  if (id !== shownTo) {
    entries.clear();
  }
  shownTo = id;
}

/** What is kept under `name` with the entry shown. */
export function keptOf(name: string): unknown {
  return entries.get(window.history.state)?.[name];
}

/** Keeps `value` under `name` with the entry shown. */
export function keep(name: string, value: unknown): void {
  const kept = entries.get(window.history.state);
  if (kept === undefined) {
    last += 1;
    window.history.replaceState(last, "");
  }
  entries.set(window.history.state, { ...kept, [name]: value });
}

/** Gives up what is kept under `name` with the entry shown. */
function giveUp(name: string): void {
  const kept = entries.get(window.history.state);
  if (kept !== undefined) {
    entries.set(window.history.state, { ...kept, [name]: undefined });
  }
}

/**
 * A state of a screen that is kept under `name`, which no other of the screen
 * has, and begins as `initial`. Another name begins anew, and so does an
 * earlier one that comes again.
 */
export function useKept<Value>(
  name: string,
  initial: Value,
): readonly [Value, (value: Value) => void] {
  const [held, setHeld] = useState(() => ({
    name,
    value: (keptOf(name) as Value | undefined) ?? initial,
  }));
  const isAnother = held.name !== name;
  if (isAnother) {
    setHeld({ name, value: initial });
  }
  const shown = useRef(name);
  useEffect(() => {
    if (shown.current !== name) {
      giveUp(shown.current);
      shown.current = name;
    }
  }, [name]);
  return [
    isAnother ? initial : held.value,
    (value) => {
      keep(name, value);
      setHeld({ name, value });
    },
  ];
}
