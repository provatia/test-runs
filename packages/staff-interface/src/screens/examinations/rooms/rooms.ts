/**
 * The rooms of an examination, as staff arrange them: those it names, and
 * every other in which one of its candidates sits.
 */
import type {
  ExaminationInFull,
  ExaminationRoom,
  RoomEntries,
  StaffMember,
  UpdateRoom,
} from "@provatia/platform-client";

import { byName } from "../../../language/by-name.ts";
import type { Language } from "../../../locales/locale.ts";
import { currentTime } from "../../../time/current.ts";
import { shownClock, shownDay, shownWindow } from "../../../time/shown.ts";

/** From when a room's candidates may enter, and after when none starts. */
export interface Hours {
  readonly opens_at: string;
  readonly closes_at: string;
}

/** A room of an examination. */
export interface Room extends Hours {
  readonly name: string;
  /** Whether its hours are its own, and not the examination's. */
  readonly isTimed: boolean;
  /** How many candidates sit in it. */
  readonly candidates: number;
  /** Who is assigned to it itself, and not with every room. */
  readonly staff: readonly StaffMember[];
}

/** The rooms of an examination of `rooms` in which a candidate sits. */
export function filled({
  rooms,
}: Pick<ExaminationInFull, "rooms">): readonly ExaminationRoom[] {
  return rooms.filter(({ entries }) => entries > 0);
}

/** How many candidates of `examination` sit in `room`, or in none. */
export function entriesIn(
  examination: Pick<ExaminationInFull, "rooms" | "without_room">,
  room?: string,
): RoomEntries {
  return (
    (room === undefined
      ? examination.without_room
      : examination.rooms.find(({ name }) => name === room)) ?? {
      entries: 0,
      without_attempt: 0,
    }
  );
}

/** The hours of `room` in `examination`, or of candidates in none. */
export function hoursOf(
  examination: Hours & Pick<ExaminationInFull, "rooms">,
  room: string | null,
): Hours {
  const { opens_at, closes_at } =
    examination.rooms.find(({ name }) => name === room) ?? {};
  return opens_at === undefined || closes_at === undefined
    ? examination
    : { opens_at, closes_at };
}

/** Whether `entered` is an instant, and not empty or the parts of a time begun. */
export function isInstant(entered: string): boolean {
  return /^\d{4}-\d{2}-\d{2}T/.test(entered);
}

/**
 * How many candidates of `examination` come later: those without an attempt,
 * where nobody may start yet.
 */
export function comingLater(
  examination: Hours & Pick<ExaminationInFull, "rooms" | "without_room">,
): number {
  const names = [undefined, ...examination.rooms.map(({ name }) => name)];
  return names
    .filter(
      (name) =>
        Date.parse(hoursOf(examination, name ?? null).opens_at) > currentTime(),
    )
    .reduce(
      (count, name) => count + entriesIn(examination, name).without_attempt,
      0,
    );
}

/** Whether a room of `examination` has hours of its own. */
export function haveHours({
  rooms,
}: Pick<ExaminationInFull, "rooms">): boolean {
  return rooms.some(({ opens_at: opens }) => opens !== undefined);
}

/** `room` as a change of its examination gives it. */
export function given({
  name,
  opens_at: opens,
  closes_at: closes,
}: ExaminationRoom): UpdateRoom {
  return { name, opens_at: opens ?? null, closes_at: closes ?? null };
}

/** `hours`, without their day where it is that of `examination`. */
export function shownHours(
  { opens_at: opens, closes_at: closes }: Hours,
  examination: Hours,
  language: Language,
): string {
  const day = shownDay(examination.opens_at, language);
  return [opens, closes].every((time) => shownDay(time, language) === day)
    ? `${shownClock(opens, language)} – ${shownClock(closes, language)}`
    : shownWindow(opens, closes, language);
}

/** The path below an examination of its report, or of that of `room`. */
export function reportOf(room?: string): string {
  return room === undefined
    ? "/report"
    : `/report?${new URLSearchParams({ room }).toString()}`;
}

/**
 * The path below an examination of the division of its candidates without a
 * room, or of those of `room`, among the others.
 */
export function divisionOf(room?: string): string {
  return room === undefined
    ? "/room-division"
    : `/room-division?${new URLSearchParams({ from: room }).toString()}`;
}

/** Whether `member` may be assigned to a room to watch over it. */
export function watches({ active, roles }: StaffMember): boolean {
  return (
    active && (roles.includes("invigilator") || roles.includes("coordinator"))
  );
}

/**
 * Whether `member` is assigned in `examination` to `room`, or to the whole of
 * it where that is `null`.
 */
export function isAssigned(
  member: Pick<StaffMember, "assignments">,
  examination: string,
  room: string | null,
): boolean {
  return member.assignments.some(
    (each) => each.examination === examination && each.room === room,
  );
}

/** Who of `members` is assigned to the whole of `examination`. */
export function assignedToWhole(
  members: readonly StaffMember[],
  examination: string,
): readonly StaffMember[] {
  return members.filter(
    (member) => watches(member) && isAssigned(member, examination, null),
  );
}

/**
 * The rooms of `examination`, with who of `members` is assigned to each, in
 * the order they open, and of those that open together by their names.
 */
export function roomsOf(
  examination: ExaminationInFull,
  members: readonly StaffMember[],
  language: Language,
): readonly Room[] {
  const watching = members.filter(watches);
  return byName(examination.rooms, ({ name }) => name, language)
    .map(({ name, entries, opens_at, closes_at }) => ({
      name,
      isTimed: opens_at !== undefined,
      opens_at: opens_at ?? examination.opens_at,
      closes_at: closes_at ?? examination.closes_at,
      candidates: entries,
      staff: watching.filter((member) =>
        isAssigned(member, examination.id, name),
      ),
    }))
    .toSorted(
      (one, other) => Date.parse(one.opens_at) - Date.parse(other.opens_at),
    );
}

/**
 * The rooms of `examination` to choose from, each with its hours once one has
 * hours of its own.
 */
export function roomChoices(
  examination: ExaminationInFull,
  language: Language,
): readonly { readonly name: string; readonly label: string }[] {
  const areTimed = haveHours(examination);
  return roomsOf(examination, [], language).map((room) => ({
    name: room.name,
    label: areTimed
      ? `${room.name}: ${shownHours(room, examination, language)}`
      : room.name,
  }));
}

/** Whether a candidate may still start in a room of these hours. */
export function isStarting({
  closes_at: closes,
}: Pick<Hours, "closes_at">): boolean {
  return Date.parse(closes) > currentTime();
}

/**
 * Whether the candidates of `examination` who are in `from`, or in no room,
 * may be divided among other rooms: one of them has not begun, and may still
 * start in another.
 */
export function isDivisible(
  examination: ExaminationInFull,
  from?: string,
): boolean {
  return (
    examination.state !== "closed" &&
    entriesIn(examination, from).without_attempt > 0 &&
    examination.rooms.some(
      ({ name }) => name !== from && isStarting(hoursOf(examination, name)),
    )
  );
}

/**
 * How many of `count` candidates each of `rooms` is given: as many as are
 * `typed` for it, and of the rest an even share, of which the first rooms have
 * one more where it does not come out even.
 */
export function sharesOf(
  count: number,
  rooms: readonly Room[],
  typed: ReadonlyMap<string, number>,
): readonly number[] {
  const sharing = rooms.filter(({ name }) => !typed.has(name));
  const rest = rooms.reduce(
    (left, { name }) => Math.max(0, left - (typed.get(name) ?? 0)),
    count,
  );
  return rooms.map(
    (room) =>
      typed.get(room.name) ??
      Math.floor(
        (rest + sharing.length - 1 - sharing.indexOf(room)) / sharing.length,
      ),
  );
}
