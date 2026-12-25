/**
 * The observation of an examination's room, its counts and who needs the
 * invigilator, or of one entry with its open attempt, read again and again
 * while a screen shows it on a page that is not hidden
 * (`specs/platform/staff-interface` "Invigilation follows the examination").
 */
import {
  type Answer,
  type Entry,
  type ObservationCounts,
  type ObservedEntry,
  whenShownAfter,
} from "@provatia/platform-client";
import { useCallback, useEffect, useRef, useState } from "react";

import { request } from "../../../api/api.ts";
import { readEvery } from "../../../api/loading.ts";
import { useRead } from "../../../api/reads.tsx";
import type { Refusal } from "../../../api/refusal.tsx";

/**
 * How long after the room reads the examination and its observation it
 * reads them again: a change shows within 5 seconds of its taking effect,
 * the reading included.
 */
export const OBSERVED_AFTER_MILLISECONDS = 2000;

/** Where an entry stands, as the API names it. */
export type EntryStanding =
  | "waiting"
  | "suspended"
  | "on_break"
  | "writing"
  | "not_started"
  | "absent"
  | "completed"
  | "withdrawn";

/**
 * Where `entry` stands, as the strings name it: an admitted entry with no
 * open attempt waits for its candidate to start one.
 */
export function standingName(
  entry: ObservedEntry,
): ObservedEntry["state"] | "notStarted" {
  return entry.state === "admitted" && entry.attempt === undefined
    ? "notStarted"
    : entry.state;
}

/** Whether the candidate of `entry` is on a break they took. */
export function isOnBreak(entry: ObservedEntry): boolean {
  return (
    entry.state === "admitted" && entry.attempt?.suspension_reason === "break"
  );
}

/** What was read last of what a screen follows. */
interface Followed<Value> {
  /** What was read, `undefined` until it is. */
  readonly value: Value | undefined;
  /** Why the last reading did not succeed, if it did not. */
  readonly refusal: Refusal | undefined;
  /** Reads it again at once, as after an intervention. */
  readonly reload: () => void;
}

/**
 * The entries of `read`, each the same object as in `earlier` where nothing
 * of it changed, so that the rows of those are not rendered again.
 */
function kept(
  earlier: readonly ObservedEntry[] | undefined,
  read: readonly ObservedEntry[],
): readonly ObservedEntry[] {
  const before = new Map(earlier?.map((entry) => [entry.id, entry]));
  return read.map((entry) => {
    const held = before.get(entry.id);
    return held !== undefined && JSON.stringify(held) === JSON.stringify(entry)
      ? held
      : entry;
  });
}

/**
 * What `read` answers, read again 2 seconds after each reading while the
 * page is shown, and at once when `key` changes; `keep` gives what is shown
 * of a reading and the one before it.
 */
function useFollowed<Value>(
  key: string,
  read: (signal: AbortSignal) => Promise<Answer<Value>>,
  keep: (earlier: Value | undefined, read: Value) => Value,
): Followed<Value> {
  const [held, setHeld] = useState<Omit<Followed<Value>, "reload">>({
    value: undefined,
    refusal: undefined,
  });
  const [readings, setReadings] = useState(0);
  // The reading of the key now; one of a key left is not shown.
  const reading = useRef(read);
  reading.current = read;
  const keeping = useRef(keep);
  keeping.current = keep;
  useEffect(() => {
    const following = new AbortController();
    const { signal } = following;
    let callOff: (() => void) | undefined;
    const observe = async () => {
      const answer = await reading.current(signal);
      if (signal.aborted) {
        return;
      }
      // What was read last stays shown when a reading is refused.
      setHeld((earlier) =>
        answer.ok
          ? {
              value: keeping.current(earlier.value, answer.value),
              refusal: undefined,
            }
          : { ...earlier, refusal: answer },
      );
      callOff = whenShownAfter(OBSERVED_AFTER_MILLISECONDS, () => {
        // observe gives a refusal, and a reading never rejects.
        void observe();
      });
    };
    void observe();
    return () => {
      following.abort();
      callOff?.();
    };
  }, [key, readings]);
  const reload = useCallback(() => {
    setReadings((count) => count + 1);
  }, []);
  // It is read again by itself, which needs no button.
  useRead(held.value === undefined && held.refusal === undefined);
  return { ...held, reload };
}

/** The observation of one entry, with its open attempt as it is now. */
export interface ObservedOne {
  readonly entry: ObservedEntry | undefined;
  readonly refusal: Refusal | undefined;
  readonly reload: () => void;
}

/** The entry `entry` of the examination `id` as it is observed, followed. */
export function useObservedEntry(id: string, entry: string): ObservedOne {
  const path = `/v1/examinations/${id}/entries/${entry}/observation`;
  const { value, refusal, reload } = useFollowed<ObservedEntry>(
    path,
    (signal) => request<ObservedEntry>("GET", path, { signal }),
    (earlier, read) => kept(earlier && [earlier], [read])[0] ?? read,
  );
  return { entry: value, refusal, reload };
}

/** A room as it was read last: its counts, and who needs the invigilator. */
export interface ObservedRoom {
  readonly counts: ObservationCounts;
  /** Those who wait for admission. */
  readonly waiting: readonly ObservedEntry[];
  /**
   * Those whose attempt is suspended; none while every attempt is, when
   * they are resumed together.
   */
  readonly suspended: readonly ObservedEntry[];
}

/** Whether every attempt of `counts`, of two at least, is suspended. */
export function areAllPaused(counts: ObservationCounts): boolean {
  return counts.suspended > 1 && counts.writing === 0;
}

/** Those of the examination `id`, in `room` if given, that stand so. */
function standingPath(
  id: string,
  standing: EntryStanding,
  room: string | undefined,
): string {
  return `/v1/examinations/${id}/observation?${new URLSearchParams({
    standing,
    ...(room === undefined ? {} : { room }),
  }).toString()}`;
}

/**
 * The room of the examination `id`, `room` or every one: its counts, and
 * then those who need the invigilator, each list read only when it counts
 * someone.
 */
async function readRoom(
  id: string,
  room: string | undefined,
  signal: AbortSignal,
): Promise<Answer<ObservedRoom>> {
  const query =
    room === undefined ? "" : `?${new URLSearchParams({ room }).toString()}`;
  const counted = await request<ObservationCounts>(
    "GET",
    `/v1/examinations/${id}/observation/counts${query}`,
    { signal },
  );
  if (!counted.ok) {
    return counted;
  }
  const counts = counted.value;
  const those = (standing: EntryStanding, count: number) =>
    count === 0
      ? Promise.resolve<Answer<readonly ObservedEntry[]>>({
          ok: true,
          value: [],
        })
      : readEvery<ObservedEntry>(standingPath(id, standing, room), { signal });
  const [waiting, suspended] = await Promise.all([
    those("waiting", counts.waiting),
    those("suspended", areAllPaused(counts) ? 0 : counts.suspended),
  ]);
  if (!waiting.ok) {
    return waiting;
  }
  if (!suspended.ok) {
    return suspended;
  }
  return {
    ok: true,
    value: { counts, waiting: waiting.value, suspended: suspended.value },
  };
}

/** The room `room` of the examination `id`, or every room, followed. */
export function useObservedRoom(
  id: string,
  room: string | undefined,
): Followed<ObservedRoom> {
  return useFollowed<ObservedRoom>(
    `${id} ${room ?? ""}`,
    (signal) => readRoom(id, room, signal),
    (earlier, read) => ({
      ...read,
      waiting: kept(earlier?.waiting, read.waiting),
      suspended: kept(earlier?.suspended, read.suspended),
    }),
  );
}

/** How `entry` is named: its candidate's name, or the record's identifier. */
export function nameOf(entry: Entry | ObservedEntry): string {
  return entry.name ?? entry.candidate_record;
}

/** What `entry` is known by beside its name. */
export function referenceOf(entry: ObservedEntry): string {
  return entry.reference ?? entry.candidate_record;
}

/** The time left in the whole test of `entry`, if it has a limit. */
export function secondsLeft(entry: ObservedEntry): number | undefined {
  // The units are given from the whole test to its parts.
  return entry.attempt?.remaining_times[0]?.seconds;
}
