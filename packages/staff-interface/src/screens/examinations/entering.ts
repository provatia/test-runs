/** What the screens that enter candidates in an examination share. */
import type { Entry, Examination } from "@provatia/platform-client";

import { detailsAt, type Refusal } from "../../api/refusal.tsx";
import type { ExaminationsStrings } from "../../locales/part-strings.ts";

/** The pointer of the room in a request that gives one. */
export const ROOM = "/room";

/** The pointer of the group in a request that enters its candidates. */
export const GROUP = "/group";

/**
 * Where a candidate whose entry is in `state` stands in an examination in the
 * state `examination`: nobody is still to come once it is closed.
 */
export function standingOf(
  state: Entry["state"],
  examination: Examination["state"],
  words: ExaminationsStrings["examinations"],
): string {
  return state === "absent" && examination === "closed"
    ? words.didNotCome
    : words.entryStates[state];
}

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
