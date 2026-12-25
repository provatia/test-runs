/** The strings of an interface in two languages. */

/** Each string of `english` beside the one of `indonesian` at its place. */
export function pairs(
  english: unknown,
  indonesian: unknown,
): [string, string][] {
  if (typeof indonesian === "object" && indonesian !== null) {
    return Object.entries(indonesian).flatMap(([key, value]) =>
      pairs((english as Record<string, unknown> | undefined)?.[key], value),
    );
  }
  return [[String(english), String(indonesian)]];
}
