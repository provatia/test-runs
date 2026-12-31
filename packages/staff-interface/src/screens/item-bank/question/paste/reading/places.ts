/**
 * Places of a text, written into the text itself while it is read, in
 * characters that no text has and that take no room there.
 */

/** The first of these characters, and how many there are. */
const FIRST = 0xfdd1;
const DIGITS = 31;

/** A place, in as many of them as the longest text takes. */
export const PLACE = /[\uFDD1-\uFDEF]{4}/g;

/** The last place that so many can write. */
export const GREATEST_PLACE = DIGITS ** 4 - 1;

/** `place` as it is written. */
export function writtenPlace(place: number): string {
  return [3, 2, 1, 0]
    .map((power) =>
      String.fromCharCode(
        FIRST + (Math.floor(place / DIGITS ** power) % DIGITS),
      ),
    )
    .join("");
}

/** The place that `digits` write. */
export function placeOf(digits: string): number {
  return Array.from(digits).reduce(
    (place, digit) => place * DIGITS + digit.charCodeAt(0) - FIRST,
    0,
  );
}

/** `text` without places. */
export function withoutPlaces(text: string): string {
  return text.replaceAll(PLACE, "");
}
