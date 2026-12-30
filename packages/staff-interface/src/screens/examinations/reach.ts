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
