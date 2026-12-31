/**
 * Whether a staff member acts on the whole of an examination, or on the
 * candidates of the rooms they are assigned to alone
 * (`specs/platform/assignments` "Operations on the whole of an examination").
 */
import type { ExaminationInFull, Me } from "@provatia/platform-client";

/** What a staff member may do, and where. */
export type Reach = Pick<Me, "assignments" | "roles" | "scopes">;

/** The assignments of `me` to `examination`, or to a room of it. */
function assignedTo(
  { assignments }: Reach,
  { id }: Pick<ExaminationInFull, "id">,
): Me["assignments"] {
  return assignments.filter(({ examination }) => examination === id);
}

/**
 * Whether `examination` has rooms, and `me` neither covers every one nor is
 * assigned to one, so that they see none of its candidates.
 */
export function isUnassigned(
  me: Reach,
  examination: Pick<ExaminationInFull, "covers_every_entry" | "id">,
): boolean {
  return (
    !examination.covers_every_entry && assignedTo(me, examination).length === 0
  );
}

/**
 * The first room of `examination` that `me` is assigned to, in which they add
 * candidates, and "" where they may give any.
 */
export function ownRoom(
  me: Reach,
  examination: Pick<ExaminationInFull, "id">,
): string {
  const rooms = me.roles.includes("administrator")
    ? []
    : assignedTo(me, examination).map(({ room }) => room);
  return rooms.includes(null) ? "" : (rooms[0] ?? "");
}

/**
 * Those of `rooms`, the rooms of `examination`, in which `me` may enter
 * somebody who goes on there, or `undefined` where an administrator has to
 * assign them first (`specs/platform/assignments` "Room given within the
 * assignments").
 */
export function roomsWithin<Room extends { readonly name: string }>(
  me: Reach,
  examination: Pick<ExaminationInFull, "covers_every_entry" | "id">,
  rooms: readonly Room[],
): readonly Room[] | undefined {
  const own = assignedTo(me, examination).map(({ room }) => room);
  if (
    me.roles.includes("administrator") ||
    own.includes(null) ||
    (rooms.length === 0 && examination.covers_every_entry)
  ) {
    return rooms;
  }
  const within = rooms.filter(({ name }) => own.includes(name));
  return within.length === 0 ? undefined : within;
}

/**
 * Whether `me` may change `examination` itself: its settings, its
 * publication, its close, and its deletion.
 */
export function changesWhole(
  { scopes }: Reach,
  examination: Pick<ExaminationInFull, "covers_every_entry">,
): boolean {
  return (
    scopes.includes("examinations:write") && examination.covers_every_entry
  );
}
