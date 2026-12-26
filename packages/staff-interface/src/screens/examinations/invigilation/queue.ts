/**
 * The order in which those who need the invigilator stand: each keeps the
 * place they came to, so that no row moves under a thumb about to press. One
 * who needs nobody any more, and so is read no more, keeps theirs, as it was
 * read last, until the list has been left alone for a while.
 */
import type { ObservedEntry } from "@provatia/platform-client";
import { useCallback, useEffect, useRef, useState } from "react";

/**
 * How long the list is left alone before those served leave it. Chosen: a
 * shorter time would move the rows while the invigilator reads the name of
 * the next, and a longer one leave the served among those who wait.
 */
const QUIET_MILLISECONDS = 4000;

/** How often it is looked at whether it has been. */
const LOOK_MILLISECONDS = 400;

/**
 * Whether `entry` waits to start, as those do who may be admitted together.
 * One who has an attempt already, at another computer or paused, is looked
 * at first.
 */
function isStarting(entry: ObservedEntry): boolean {
  return entry.state === "waiting" && entry.attempt === undefined;
}

/** When `entry` began to wait; one that is paused stands first. */
function since({ waiting_began_at: time }: ObservedEntry): number {
  return time === undefined ? 0 : Date.parse(time);
}

/** A place in the queue. */
interface Place {
  /** The entry in it, as it was read last. */
  readonly entry: ObservedEntry;
  /** Whether it needs the invigilator still. */
  readonly needs: boolean;
}

/**
 * The places of `before` once `entries` alone need the invigilator, with
 * those who had none after them, who has waited longest first.
 */
function placesAfter(
  before: readonly Place[],
  entries: readonly ObservedEntry[],
): readonly Place[] {
  const read = new Map(entries.map((entry) => [entry.id, entry]));
  const placed = new Set(before.map(({ entry }) => entry.id));
  return [
    ...before.map(({ entry }) => ({
      entry: read.get(entry.id) ?? entry,
      needs: read.has(entry.id),
    })),
    ...[...read.values()]
      .filter(({ id }) => !placed.has(id))
      .toSorted((one, other) => since(one) - since(other))
      .map((entry) => ({ entry, needs: true })),
  ];
}

/** Those who came to need the invigilator at one reading. */
interface Coming {
  /** Which one it is, since the same may come again. */
  readonly number: number;
  readonly entries: readonly ObservedEntry[];
}

/** The queue of some entries. */
export interface Queue {
  /** Those to look at one by one, each as it is observed now. */
  readonly looked: readonly ObservedEntry[];
  /** Those who wait to start. */
  readonly starting: readonly ObservedEntry[];
  /** Those of the two that need nobody any more, by identifier. */
  readonly served: ReadonlySet<string>;
  /** Those who came last, none of whom stood there at first. */
  readonly came: Coming;
  /** Is told of each touch of the list, with a pointer or a key. */
  readonly onTouch: () => void;
}

/** The queue of `entries`, those who need the invigilator. */
export function useQueue(entries: readonly ObservedEntry[]): Queue {
  const [read, setRead] = useState(entries);
  const [places, setPlaces] = useState(() => placesAfter([], entries));
  const [came, setCame] = useState<Coming>({ number: 0, entries: [] });
  const touchedAt = useRef(0);
  if (read !== entries) {
    setRead(entries);
    const next = placesAfter(places, entries);
    setPlaces(next);
    const needed = new Set(
      places.filter(({ needs }) => needs).map(({ entry }) => entry.id),
    );
    const coming = next
      .filter(({ entry, needs }) => needs && !needed.has(entry.id))
      .map(({ entry }) => entry);
    if (coming.length > 0) {
      setCame({ number: came.number + 1, entries: coming });
    }
  }

  const served = places.filter(({ needs }) => !needs);
  const isSettling = served.length > 0;
  useEffect(() => {
    if (!isSettling) {
      return undefined;
    }
    const timer = setInterval(() => {
      if (Date.now() - touchedAt.current > QUIET_MILLISECONDS) {
        setPlaces((before) => before.filter(({ needs }) => needs));
      }
    }, LOOK_MILLISECONDS);
    return () => clearInterval(timer);
  }, [isSettling]);

  // One who is served stays among those they stood with.
  const standing = places.map(({ entry }) => entry);
  return {
    looked: standing.filter((entry) => !isStarting(entry)),
    starting: standing.filter(isStarting),
    served: new Set(served.map(({ entry }) => entry.id)),
    came,
    onTouch: useCallback(() => {
      touchedAt.current = Date.now();
    }, []),
  };
}
