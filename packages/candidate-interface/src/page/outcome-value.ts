/**
 * The text of a value of an outcome, which the result pages and the score
 * board show alike.
 */
import { numberOf } from "@provatia/kernel-client";
import type { QtiValue } from "@provatia/platform-client";

import type { Language, Strings } from "../locales/locale.ts";

/** The text of the single value `value` holds, in `language`. */
export function shownValue(
  value: QtiValue,
  language: Language,
  strings: Pick<Strings["result"], "no" | "yes">,
): string {
  const number = numberOf(value);
  if (number !== undefined) {
    return new Intl.NumberFormat(language).format(number);
  }
  const [held] =
    "base" in value && value.base !== null ? Object.values(value.base) : [];
  if (typeof held === "boolean") {
    return held ? strings.yes : strings.no;
  }
  // A point, a pair, or a duration is written as the binding writes it.
  return Array.isArray(held)
    ? held.join(" ")
    : typeof held === "string" || typeof held === "number"
      ? String(held)
      : "";
}
