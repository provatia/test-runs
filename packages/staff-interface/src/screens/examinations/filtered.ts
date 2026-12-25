/** The search of a list that a screen holds whole, as it is typed. */
import { useMemo } from "react";

import { useKept } from "../../navigation/kept.ts";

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
  const found = useMemo(() => {
    const wanted = sought.toLocaleLowerCase();
    return wanted === ""
      ? entries
      : entries.filter((entry) =>
          textOf(entry).toLocaleLowerCase().includes(wanted),
        );
  }, [entries, sought, textOf]);
  return { found, sought, onSearch: setSought };
}
