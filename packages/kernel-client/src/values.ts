/**
 * Values of the JSON binding of QTI values, in which both APIs give a score
 * and an outcome.
 */
import type { QtiValue } from "./types.js";

/**
 * The number `value` holds when it is a single `float` or `integer`, such
 * as `{"base": {"float": 4}}`; otherwise `undefined`.
 *
 * @example
 * ```ts
 * import { numberOf } from "@provatia/kernel-client";
 *
 * console.log(numberOf({ base: { integer: 12 } })); // 12
 * console.log(numberOf({ list: { string: ["a"] } })); // undefined
 * ```
 */
export function numberOf(value: QtiValue): number | undefined {
  if (!("base" in value) || value.base === null) {
    return undefined;
  }
  const held = value.base["float"] ?? value.base["integer"];
  return typeof held === "number" ? held : undefined;
}
