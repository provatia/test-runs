/**
 * The rooms of an examination, as staff arrange them: those its candidates
 * sit in, those with hours of their own, and those staff are assigned to.
 */
import type { ExaminationInFull, StaffMember } from "@provatia/platform-client";

import { byName } from "../../../language/by-name.ts";
import type { Language } from "../../../locales/locale.ts";
import { shownClock, shownDay, shownWindow } from "../../../time/shown.ts";

/** From when a room's candidates may enter, and after when none starts. */
export interface Hours {
  readonly opens_at: string;
  readonly closes_at: string;
}

/** A room of an examination. */
export interface Room extends Hours {
  readonly name: string;
  /** How many candidates sit in it. */
  readonly candidates: number;
  /** Who is assigned to it itself, and not with every room. */
  readonly staff: readonly StaffMember[];
}

/** The hours of `room` in `examination`, or of candidates in none. */
export function hoursOf(
  examination: Hours & Pick<ExaminationInFull, "room_hours">,
  room: string | null,
): Hours {
  return (
    examination.room_hours?.find((hours) => hours.room === room) ?? examination
  );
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
  const { id, rooms, room_hours: hours = [] } = examination;
  const watching = members.filter(watches);
  const assigned = watching
    .flatMap(({ assignments }) => assignments)
    .flatMap((each) =>
      each.examination === id && each.room !== null ? [each.room] : [],
    );
  const names = new Set([
    ...rooms.map(({ name }) => name),
    ...hours.map(({ room }) => room),
    ...assigned,
  ]);
  return byName([...names], (name) => name, language)
    .map((name) => {
      const { opens_at, closes_at } = hoursOf(examination, name);
      return {
        name,
        opens_at,
        closes_at,
        candidates: rooms.find((room) => room.name === name)?.entries ?? 0,
        staff: watching.filter((member) => isAssigned(member, id, name)),
      };
    })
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
  const haveHours = (examination.room_hours ?? []).length > 0;
  return roomsOf(examination, [], language).map((room) => ({
    name: room.name,
    label: haveHours
      ? `${room.name}: ${shownHours(room, examination, language)}`
      : room.name,
  }));
}
