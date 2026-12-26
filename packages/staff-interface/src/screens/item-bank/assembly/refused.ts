/** What a refusal names of the parts of an assembly, by their keys. */
import type { Refusal } from "../../../api/refusal.tsx";
import type { Draft } from "./draft.ts";
import { pointersOf } from "./request.ts";

/**
 * The members that the last refusal names of each section and item, by its
 * key: the empty member for what is refused itself.
 */
export type RefusedMembers = ReadonlyMap<string, readonly string[]>;

/**
 * The member of an item or a question set refused itself in a test whose score
 * is out of 100: it is gone, or a question of it declares no maximum.
 */
export const WITHOUT_MAXIMUM = "maximum";

/** The members of what the last refusal does not name. */
export const NO_MEMBERS: readonly string[] = [];

/**
 * Whether `pointer` names what a test holds and its form does not ask: an
 * identifier, or a rule for answering stated through the API.
 */
export function hasNoField(pointer: string): boolean {
  return /\/(qti_identifier$|rules\b)/.test(pointer);
}

/** The pointers of `refusal`. */
export function refusedPointers(
  refusal: Refusal | undefined,
): readonly string[] {
  return (refusal?.problem?.errors ?? []).flatMap((entry) =>
    "field" in entry ? [entry.field] : [],
  );
}

/** What `pointers`, of the request that `sent` was sent as, name of it. */
export function refusedMembers(
  pointers: readonly string[],
  sent: Draft | undefined,
): RefusedMembers {
  const refused = new Map<string, readonly string[]>();
  if (sent === undefined) {
    return refused;
  }
  const keys = new Map(
    [...pointersOf(sent)].map(([key, pointer]) => [pointer, key] as const),
  );
  for (const pointer of pointers) {
    const end = pointer.lastIndexOf("/");
    const itself = keys.get(pointer);
    const key = itself ?? keys.get(pointer.slice(0, end));
    if (key !== undefined) {
      const member = itself === undefined ? pointer.slice(end + 1) : "";
      const mayLackMaximum =
        sent.scale === "out_of_100" &&
        (member === "" || member === "question_set");
      refused.set(key, [
        ...(refused.get(key) ?? NO_MEMBERS),
        mayLackMaximum ? WITHOUT_MAXIMUM : member,
      ]);
    }
  }
  return refused;
}
