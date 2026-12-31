/**
 * The keyboard a touch screen offers for a number of at least `minimum`, whole
 * where `isWhole` says so: one of digits alone lacks a minus sign on some, so
 * a number that may be below zero is given the whole one.
 */
export function numberKeys(
  isWhole: boolean,
  minimum: number | undefined,
): "text" | "numeric" | "decimal" {
  return minimum === undefined || minimum < 0
    ? "text"
    : isWhole
      ? "numeric"
      : "decimal";
}
