/**
 * The order in which things are found by their names. A service lists them as
 * they were made: in PostgreSQL an index by the values of numbers needs a
 * collation of ICU, whose order an upgrade of the system may change, and with
 * it which rows the index finds.
 */

/**
 * `things` in the order of the names that `nameOf` gives them, by the
 * alphabet of `language` and the values of the numbers in them, as `X-2`
 * stands before `X-10`.
 */
export function byName<Thing>(
  things: readonly Thing[],
  nameOf: (thing: Thing) => string,
  language: string,
): readonly Thing[] {
  const { compare } = new Intl.Collator(language, { numeric: true });
  return things.toSorted((one, other) => compare(nameOf(one), nameOf(other)));
}
