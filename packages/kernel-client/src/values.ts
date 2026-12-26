/**
 * Values of the JSON binding of QTI values, in which both APIs give a score
 * and an outcome, and the kernel takes a response.
 */
import type { QtiValue } from "./types.js";

/**
 * The JSON text that `value` is sent as. Half a surrogate pair and U+0000, one
 * of which text copied from elsewhere may hold, go as U+FFFD: the kernel
 * refuses a body with either, and so each later version of an answer with it.
 */
export function jsonText(value: unknown): string {
  return JSON.stringify(value, (_name, held: unknown) =>
    typeof held === "string"
      ? held.toWellFormed().replaceAll("\0", "\ufffd")
      : held,
  );
}

/**
 * The number `value` holds when it is a single `float` or `integer`, such
 * as `{"base": {"float": 4}}`; otherwise `undefined`.
 */
export function numberOf(value: QtiValue): number | undefined {
  if (!("base" in value) || value.base === null) {
    return undefined;
  }
  const held = value.base["float"] ?? value.base["integer"];
  return typeof held === "number" ? held : undefined;
}
