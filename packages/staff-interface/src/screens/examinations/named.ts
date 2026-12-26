/** Requests that name the entries they act on, such as those shown. */

/** The entries the API lets one request name at most. */
const MAX_NAMED = 1000;

/** `entries` in as many parts as it takes requests to name them all. */
export function partsOf<Entry>(
  entries: readonly Entry[],
): readonly (readonly Entry[])[] {
  return Array.from(
    { length: Math.ceil(entries.length / MAX_NAMED) },
    (_, index) => entries.slice(index * MAX_NAMED, (index + 1) * MAX_NAMED),
  );
}
