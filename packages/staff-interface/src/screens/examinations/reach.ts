/**
 * Whether a staff member acts on the whole of an examination, or on the
 * candidates of the rooms they are assigned to alone
 * (`specs/platform/assignments` "Operations on the whole of an examination").
 */
import type { ExaminationInFull, Me } from "@provatia/platform-client";

/** What a staff member may do, and where. */
export type Reach = Pick<Me, "assignments" | "roles" | "scopes">;

/**
 * Whether `me` may change `examination` itself: its settings, its
 * publication, its close, and its deletion. One who has no assignment reads
 * an examination with rooms as one without, and is told by the refusal.
 */
export function changesWhole(
  { assignments, roles, scopes }: Reach,
  { id, rooms }: Pick<ExaminationInFull, "id" | "rooms">,
): boolean {
  const assigned = assignments.filter(({ examination }) => examination === id);
  return (
    scopes.includes("examinations:write") &&
    (roles.includes("administrator") ||
      assigned.some(({ room }) => room === null) ||
      (rooms.length === 0 && assigned.length === 0))
  );
}
