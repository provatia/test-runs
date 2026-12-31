/** The search of a list that the interface holds whole, as it is typed. */
import { useMemo } from "react";

import { asSeen, plain } from "../../language/entered-text.ts";
import { useKept } from "../../navigation/kept.ts";

/**
 * The entries of `entries` whose text `sought` is in, as names are read or as
 * numbers are.
 */
export function holding<Value>(
  entries: readonly Value[],
  textOf: (entry: Value) => string,
  sought: string,
): readonly Value[] {
  if (sought === "") {
    return entries;
  }
  const wanted = [asSeen(sought), plain(sought)].map((text) =>
    text.toLocaleLowerCase(),
  );
  return entries.filter((entry) => {
    const text = textOf(entry).toLocaleLowerCase();
    return wanted.some((each) => text.includes(each));
  });
}

/** The entries of `entries` that a name or a number typed is in. */
export function useFiltered<Value>(
  entries: readonly Value[],
  textOf: (entry: Value) => string,
): {
  readonly found: readonly Value[];
  readonly sought: string;
  readonly onSearch: (text: string) => void;
} {
  const [sought, setSought] = useKept("sought", "");
  const found = useMemo(
    () => holding(entries, textOf, sought),
    [entries, textOf, sought],
  );
  return { found, sought, onSearch: setSought };
}
