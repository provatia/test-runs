/**
 * The rows of a list a staff member chooses, such as the items to export,
 * each by a checkbox of its own. A choice renders again the checkbox
 * pressed and what reads the choice, and no row of the list.
 */
import { type ReactNode, useState, useSyncExternalStore } from "react";

import { Checkbox } from "../components/index.ts";

/** What is chosen of a list, each under the key of its row. */
export interface Choices<Value> {
  /** Calls `listener` whenever the choice changes; returns its removal. */
  readonly subscribe: (listener: () => void) => () => void;
  /** What is chosen, in the order it was. */
  readonly chosen: () => readonly Value[];
  readonly has: (key: string) => boolean;
  readonly add: (key: string, value: Value) => void;
  readonly remove: (key: string) => void;
  /** Chooses `entries`, each with the key of its row, and no other. */
  readonly reset: (entries?: Iterable<readonly [string, Value]>) => void;
}

/** A choice of nothing. */
function createChoices<Value>(): Choices<Value> {
  const listeners = new Set<() => void>();
  const held = new Map<string, Value>();
  let chosen: readonly Value[] = [];
  const changed = () => {
    chosen = [...held.values()];
    for (const listener of listeners) {
      listener();
    }
  };
  return {
    subscribe: (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    chosen: () => chosen,
    has: (key) => held.has(key),
    add: (key, value) => {
      held.set(key, value);
      changed();
    },
    remove: (key) => {
      held.delete(key);
      changed();
    },
    reset: (entries = []) => {
      held.clear();
      for (const [key, value] of entries) {
        held.set(key, value);
      }
      changed();
    },
  };
}

/** The choice a screen holds, the same object at every render. */
export function useChoices<Value>(): Choices<Value> {
  const [choices] = useState(createChoices<Value>);
  return choices;
}

/** What is chosen of `choices`, kept current. */
export function useChosen<Value>(choices: Choices<Value>): readonly Value[] {
  return useSyncExternalStore(choices.subscribe, choices.chosen);
}

/** The checkbox that chooses `value`, whose row has the key `rowKey`. */
export function ChoiceBox<Value>({
  choices,
  rowKey,
  value,
  label,
}: {
  readonly choices: Choices<Value>;
  readonly rowKey: string;
  readonly value: Value;
  readonly label: string;
}): ReactNode {
  const isChosen = useSyncExternalStore(choices.subscribe, () =>
    choices.has(rowKey),
  );
  return (
    <Checkbox
      label={label}
      isLabelHidden
      isSelected={isChosen}
      onChange={(isSelected) => {
        if (isSelected) {
          choices.add(rowKey, value);
        } else {
          choices.remove(rowKey);
        }
      }}
    />
  );
}
