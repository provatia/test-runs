import type { QtiValue } from "@provatia/kernel-client";

/** The members a QTI value in its JSON binding has, of which it has one. */
const QTI_VALUE_MEMBERS = new Set(["base", "list", "record"]);

/**
 * Whether `value` has the form of a value in the JSON binding of QTI
 * values: an object, not an array, with one member, `base`, `list`, or
 * `record`. The kernel checks a value against the response declarations
 * of the item it is saved for, and refuses one that does not match them.
 */
export function isQtiValue(value: unknown): value is QtiValue {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return false;
  }
  const members = Object.keys(value);
  return members.length === 1 && QTI_VALUE_MEMBERS.has(members[0] ?? "");
}
