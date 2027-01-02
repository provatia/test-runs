/**
 * The observation of an examination's room, its counts and who needs the
 * invigilator, read again and again while a screen shows it on a page that is
 * not hidden (`specs/platform/staff-interface/invigilation` "Invigilation
 * follows the examination").
 */
import type {
  Answer,
  Entry,
  ObservationCounts,
  ObservedEntry,
} from "@provatia/platform-client";
import { useMemo } from "react";

import { request } from "../../../api/api.ts";
import { readEvery } from "../../../api/lists.ts";
import { type Loaded, type Reader, useReading } from "../../../api/loading.ts";
import { minutesSince } from "../../../time/shown.ts";

/**
 * How long after the room reads the examination and its observation it
 * reads them again: a change shows within 5 seconds of its taking effect,
 * the reading included.
 */
export const OBSERVED_AFTER_MILLISECONDS = 2000;

/** Every place where an entry stands, as the API names and counts them. */
const ENTRY_STANDINGS = [
  "waiting",
  "suspended",
  "on_break",
  "cut_off",
  "awaiting_engine",
  "writing",
  "not_started",
  "absent",
  "refused",
  "completed",
  "withdrawn",
] as const;

export type EntryStanding = (typeof ENTRY_STANDINGS)[number];

/** How many entries `counts` counts, wherever they stand. */
export function everyoneIn(counts: ObservationCounts): number {
  return ENTRY_STANDINGS.reduce((sum, standing) => sum + counts[standing], 0);
}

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

/**
 * Since when nothing has been heard of the candidate of `entry`, paused or
 * not, or `undefined` while they are connected.
 */
export function unheardSince(entry: ObservedEntry): string | undefined {
  return entry.state === "admitted" ? entry.attempt?.last_heard_at : undefined;
}

/** As {@link unheardSince}, of one whose time goes on meanwhile. */
export function cutOffSince(entry: ObservedEntry): string | undefined {
  return entry.attempt?.state === "in_progress"
    ? unheardSince(entry)
    : undefined;
}

/**
 * For how many minutes the CAT engine that `entry` waits for fails, or
 * `undefined` where it waits for none, or is cut off.
 */
export function minutesWithoutEngine(entry: ObservedEntry): number | undefined {
  const since = entry.attempt?.cat_engine_failed_at;
  return entry.state !== "admitted" ||
    entry.attempt?.state !== "in_progress" ||
    cutOffSince(entry) !== undefined ||
    since === undefined
    ? undefined
    : minutesSince(since);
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

/** A room as it was read last: its counts, and who needs the invigilator. */
export interface ObservedRoom {
  /** Its name, or `undefined` for every room. */
  readonly room: string | undefined;
  readonly counts: ObservationCounts;
  /** Those who wait for admission. */
  readonly waiting: readonly ObservedEntry[];
  /**
   * Those whose attempt is suspended; none while every attempt is, with the
   * examination as a whole, when they are resumed together.
   */
  readonly suspended: readonly ObservedEntry[];
  /** Those of whom nothing is heard. */
  readonly cutOff: readonly ObservedEntry[];
  /** Those who wait for a CAT engine that fails. */
  readonly withoutEngine: readonly ObservedEntry[];
}

/**
 * Whether `entry` waits to go on with an attempt that staff paused, so that
 * nobody writes at the computer it leaves.
 */
export function isComingBack({ state, attempt }: ObservedEntry): boolean {
  return (
    state === "waiting" &&
    attempt?.state === "suspended" &&
    attempt.suspension_reason !== "break"
  );
}

/** Whether `entry` is paused, and not alone: resuming everyone resumes it. */
export function isPausedWithOthers({ attempt }: ObservedEntry): boolean {
  return (
    attempt?.state === "suspended" &&
    attempt.suspension_reason !== "break" &&
    attempt.suspended_by?.extent !== "entry"
  );
}

/** Whether every attempt of `counts`, of two at least, is suspended. */
export function areAllPaused(counts: ObservationCounts): boolean {
  const going = counts.writing + counts.cut_off + counts.awaiting_engine;
  return counts.suspended > 1 && going === 0;
}

/** Those of the examination `id`, in `room` if given, that stand so. */
export function standingPath(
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
 * Reads the room of the examination `id`, `room` or every one: its counts at
 * the path given, and then those who need the invigilator, each list only when
 * it counts someone.
 */
function roomReader(
  id: string,
  room: string | undefined,
): Reader<ObservedRoom> {
  let earlier: ObservedRoom | undefined;
  return async (path, signal) => {
    const counted = await request<ObservationCounts>("GET", path, { signal });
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
        : readEvery<ObservedEntry>(standingPath(id, standing, room), {
            signal,
          });
    const [waiting, suspended, cutOff, withoutEngine] = await Promise.all([
      those("waiting", counts.waiting),
      those(
        "suspended",
        counts.examination_suspended && areAllPaused(counts)
          ? 0
          : counts.suspended,
      ),
      those("cut_off", counts.cut_off),
      those("awaiting_engine", counts.awaiting_engine),
    ]);
    if (!waiting.ok) {
      return waiting;
    }
    if (!suspended.ok) {
      return suspended;
    }
    if (!cutOff.ok) {
      return cutOff;
    }
    if (!withoutEngine.ok) {
      return withoutEngine;
    }
    earlier = {
      room,
      counts,
      waiting: kept(earlier?.waiting, waiting.value),
      suspended: kept(earlier?.suspended, suspended.value),
      cutOff: kept(earlier?.cutOff, cutOff.value),
      withoutEngine: kept(earlier?.withoutEngine, withoutEngine.value),
    };
    return { ok: true, value: earlier };
  };
}

/** The room `room` of the examination `id`, or every room, followed. */
export function useObservedRoom(
  id: string,
  room: string | undefined,
): Loaded<ObservedRoom> {
  const query =
    room === undefined ? "" : `?${new URLSearchParams({ room }).toString()}`;
  return useReading(
    `/v1/examinations/${id}/observation/counts${query}`,
    useMemo(() => roomReader(id, room), [id, room]),
    { followedAfter: OBSERVED_AFTER_MILLISECONDS },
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
