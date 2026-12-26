/**
 * Whether a staff member acts on the whole of an examination, or on the
 * candidates of the rooms they are assigned to alone
 * (`specs/platform/assignments` "Operations on the whole of an examination").
 */
import type { ExaminationInFull, Me } from "@provatia/platform-client";

import { filled } from "./rooms/rooms.ts";

/** What a staff member may do, and where. */
export type Reach = Pick<Me, "assignments" | "roles" | "scopes">;

/**
 * Whether `me` acts on every candidate of `examination`. One who has no
 * assignment reads an examination with rooms as one without, and is told by
 * the refusal.
 */
export function coversWhole(
  { assignments, roles }: Reach,
  examination: Pick<ExaminationInFull, "id" | "rooms">,
): boolean {
  const assigned = assignments.filter(
    (each) => each.examination === examination.id,
  );
  return (
    roles.includes("administrator") ||
    assigned.some(({ room }) => room === null) ||
    (assigned.length === 0 && filled(examination).length === 0)
  );
}

/**
 * The first room of `examination` that `me` is assigned to, where they read
 * the entries of their own rooms alone, and "" where they read them all.
 */
export function ownRoom(
  me: Reach,
  examination: Pick<ExaminationInFull, "id" | "rooms">,
): string {
  const assigned = me.assignments.find(
    (each) => each.examination === examination.id,
  );
  return coversWhole(me, examination) ? "" : (assigned?.room ?? "");
}

/**
 * Whether `me` may change `examination` itself: its settings, its
 * publication, its close, and its deletion.
 */
export function changesWhole(
  me: Reach,
  examination: Pick<ExaminationInFull, "id" | "rooms">,
): boolean {
  return (
    me.scopes.includes("examinations:write") && coversWhole(me, examination)
  );
}
