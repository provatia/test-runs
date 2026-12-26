/** The `id` of each thing an author writes, by which a response names it. */

/** The letters, and after them `A1` and so on, that name options. */
export function identifierAt(index: number): string {
  const letter = String.fromCharCode(65 + (index % 26));
  return index < 26 ? letter : `${letter}${String(Math.floor(index / 26))}`;
}

/** An `id` that none of `taken` has. */
export function freeIdentifier(taken: readonly (string | undefined)[]): string {
  const names = new Set(taken);
  let index = 0;
  while (names.has(identifierAt(index))) {
    index += 1;
  }
  return identifierAt(index);
}

/**
 * An `id` drawn by chance that none of `taken` has, which begins with `start`,
 * for what candidates find in another order than it was written in: an `id`
 * that followed from the writing would tell that order, and with it what is
 * right, to who reads the source of the page.
 */
export function drawnIdentifier(
  taken: readonly (string | undefined)[],
  start = "n",
): string {
  const names = new Set(taken);
  let name: string;
  do {
    const [drawn = 0] = crypto.getRandomValues(new Uint32Array(1));
    name = `${start}${drawn.toString(36)}`;
  } while (names.has(name));
  return name;
}

/**
 * What names a line that is added to a question, a letter while it is new. Of
 * one that was saved, which has `spent` some, a version before the one that
 * was read may have had any letter, and responses to that version are scored
 * again by this one, so there each is drawn by chance.
 */
export function namingAfter(
  spent: readonly string[] | undefined,
): (taken: readonly (string | undefined)[]) => string {
  return spent === undefined ? freeIdentifier : drawnIdentifier;
}
