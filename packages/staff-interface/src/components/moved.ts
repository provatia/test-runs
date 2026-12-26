/** What a list is once an entry of it was moved, such as by `OrderedList`. */

/** `list` with what stands at `from` moved to `to`. */
export function withMoved<Item>(
  list: readonly Item[],
  from: number,
  to: number,
): readonly Item[] {
  return list
    .toSpliced(from, 1)
    .toSpliced(to, 0, ...list.slice(from, from + 1));
}
