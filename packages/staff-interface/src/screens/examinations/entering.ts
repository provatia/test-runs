/** What the screens that enter candidates in an examination share. */
import { detailsAt, type Refusal } from "../../api/refusal.tsx";

/** The pointer of the room in a request that gives one. */
export const ROOM = "/room";

/** The pointer of the group in a request that enters its candidates. */
export const GROUP = "/group";

/**
 * Whether `refusal` is that of a group with candidates in rooms the staff
 * member is not assigned to, of whom an administrator alone enters any.
 */
export function isGroupOfOtherRooms(refusal: Refusal | undefined): boolean {
  return (
    refusal?.problem?.code === "not_assigned" &&
    detailsAt(refusal, GROUP).length > 0
  );
}
