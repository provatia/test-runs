/**
 * The order in which those who need the invigilator stand: each keeps the
 * place they came to, so that no row moves under a thumb about to press. One
 * who needs nobody any more, and so is read no more, keeps theirs, as it was
 * read last, until the list has been left alone for a while.
 */
import type { ObservedEntry } from "@provatia/platform-client";
import { useCallback, useEffect, useRef, useState } from "react";

import { isOnBreak } from "./observation.ts";

/**
 * How long the list is left alone before those served leave it. Chosen: a
 * shorter time would move the rows while the invigilator reads the name of
 * the next, and a longer one leave the served among those who wait.
 */
const QUIET_MILLISECONDS = 4000;

/** How often it is looked at whether it has been. */
const LOOK_MILLISECONDS = 400;

/** Whether `entry` needs the invigilator, as one on a break does not. */
export function isNeeding(entry: ObservedEntry): boolean {
  return (
    entry.state === "waiting" ||
    (entry.attempt?.state === "suspended" && !isOnBreak(entry))
  );
}

/**
 * Whether `entry` waits to start, as those do who may be admitted together.
 * One who has an attempt already, at another computer or paused, is looked
 * at first.
 */
export function isStarting(entry: ObservedEntry): boolean {
  return entry.state === "waiting" && entry.attempt === undefined;
}

/** When `entry` began to wait; one that is paused stands first. */
function since({ waiting_began_at: time }: ObservedEntry): number {
  return time === undefined ? 0 : Date.parse(time);
}

/** The place of an entry in the queue, among those it came to. */
interface Place {
  readonly entry: string;
  readonly isStarting: boolean;
  /** The entry as it was read last, which one served keeps. */
  readonly read: ObservedEntry;
}

/** The queue of some entries. */
export interface Queue {
  /** Those to look at one by one, each as it is observed now. */
  readonly looked: readonly ObservedEntry[];
  /** Those who wait to start. */
  readonly starting: readonly ObservedEntry[];
  /** Those of the two that need nobody any more, by identifier. */
  readonly served: ReadonlySet<string>;
  /** Those who came last. */
  readonly came: readonly ObservedEntry[];
  /** Is told of each touch of the list, with a pointer or a key. */
  readonly onTouch: () => void;
}

/** The queue of `entries`, those who need the invigilator. */
export function useQueue(entries: readonly ObservedEntry[]): Queue {
  const [order, setOrder] = useState<readonly Place[]>([]);
  const [came, setCame] = useState<readonly ObservedEntry[]>([]);
  const touchedAt = useRef(0);
  const observed = new Map(entries.map((entry) => [entry.id, entry]));
  const places = new Set(order.map(({ entry }) => entry));
  const next = entries
    .filter((entry) => isNeeding(entry) && !places.has(entry.id))
    .toSorted((one, other) => since(one) - since(other));
  const isReadAgain = order.some(({ entry, read }) => {
    const now = observed.get(entry);
    return now !== undefined && now !== read;
  });
  if (next.length > 0 || isReadAgain) {
    setOrder([
      ...order.map((place) => ({
        ...place,
        read: observed.get(place.entry) ?? place.read,
      })),
      ...next.map((entry) => ({
        entry: entry.id,
        isStarting: isStarting(entry),
        read: entry,
      })),
    ]);
  }
  if (next.length > 0) {
    setCame(next);
  }

  const rows = order.map((place) => {
    const needs = observed.has(place.entry);
    const entry = observed.get(place.entry) ?? place.read;
    // One who is served stays among those they stood with.
    return {
      entry,
      needs,
      isStarting: needs ? isStarting(entry) : place.isStarting,
    };
  });

  const kept = rows
    .filter(({ needs }) => needs)
    .map(({ entry }) => entry.id)
    .join(" ");
  const isSettling = rows.some(({ needs }) => !needs);
  useEffect(() => {
    if (!isSettling) {
      return undefined;
    }
    const timer = setInterval(() => {
      if (Date.now() - touchedAt.current > QUIET_MILLISECONDS) {
        const left = new Set(kept.split(" "));
        setOrder((before) => before.filter(({ entry }) => left.has(entry)));
      }
    }, LOOK_MILLISECONDS);
    return () => {
      clearInterval(timer);
    };
  }, [isSettling, kept]);

  const of = (areStarting: boolean) =>
    rows
      .filter((row) => row.isStarting === areStarting)
      .map(({ entry }) => entry);
  return {
    looked: of(false),
    starting: of(true),
    served: new Set(
      rows.filter(({ needs }) => !needs).map(({ entry }) => entry.id),
    ),
    came,
    onTouch: useCallback(() => {
      touchedAt.current = Date.now();
    }, []),
  };
}
