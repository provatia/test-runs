/** Entries that candidates match, each with one of the matches or several. */
import { isBlank } from "../words.ts";
import {
  type Asked,
  asRead,
  columnOf,
  type DraftColumn,
  type DraftPair,
  type DraftPairs,
  type Fault,
  heldFaultsIn,
  inOrder,
  lineFaults,
  lineOf,
  type Place,
  pointsForOf,
  type Stated,
  withDrawn,
  withTimes,
  written,
} from "./asked.ts";
import { chooseFaults, chooseMembers, chooseOf } from "./choose.ts";
import { drawnIdentifier } from "./identifiers.ts";

/** The `id` of each entry and each match of `pairs`. */
function namesOf({ entries, matches }: DraftPairs): readonly string[] {
  return [...entries, ...matches].map(({ id }) => id);
}

/** An empty match, whose `id` is none of `taken`, matched once. */
function emptyMatch(taken: readonly string[]): DraftColumn {
  return { id: drawnIdentifier(taken), text: "", takes: 1 };
}

/**
 * `pairs` with an empty entry after the others, and its empty match, neither
 * of which has an `id` of `spent`.
 */
export function withPair(
  pairs: DraftPairs,
  spent: readonly string[] = [],
): DraftPairs {
  const taken = [...namesOf(pairs), ...spent];
  const match = emptyMatch(taken);
  const id = drawnIdentifier([...taken, match.id]);
  return {
    entries: [...pairs.entries, { id, text: "", rights: [match.id] }],
    matches: [...pairs.matches, match],
    shown: withDrawn(pairs.shown, match.id),
  };
}

/**
 * `pairs` with an empty match whose `id` is none of `spent`, of `entry` if one
 * is given.
 */
export function withMatch(
  pairs: DraftPairs,
  spent: readonly string[] = [],
  entry?: DraftPair,
): DraftPairs {
  const match = emptyMatch([...namesOf(pairs), ...spent]);
  return {
    matches: [...pairs.matches, match],
    shown: withDrawn(pairs.shown, match.id),
    entries: pairs.entries.map((each) =>
      each === entry ? { ...each, rights: [...each.rights, match.id] } : each,
    ),
  };
}

/**
 * `pairs` with `text` as its match `id`, or as that of `entry` alone, if one is
 * given: where another has it too, `entry` gets a match of its own, whose `id`
 * is none of `spent`. The answers that candidates gave name the match of the
 * others by the `id` it keeps.
 */
export function withMatchText(
  pairs: DraftPairs,
  id: string,
  text: string,
  spent: readonly string[] = [],
  entry?: DraftPair,
): DraftPairs {
  const isShared =
    entry !== undefined &&
    pairs.entries.some((each) => each !== entry && each.rights.includes(id));
  if (!isShared) {
    return {
      ...pairs,
      matches: pairs.matches.map((match) =>
        match.id === id ? { ...match, text } : match,
      ),
    };
  }
  const own = drawnIdentifier([...namesOf(pairs), ...spent]);
  return {
    matches: pairs.matches.flatMap((match) =>
      match.id === id ? [match, { ...match, id: own, text }] : [match],
    ),
    shown: withDrawn(pairs.shown, own),
    entries: pairs.entries.map((each) =>
      each === entry
        ? { ...each, rights: each.rights.map((of) => (of === id ? own : of)) }
        : each,
    ),
  };
}

/** `pairs` without the match `id`. */
export function withoutMatch(pairs: DraftPairs, id: string): DraftPairs {
  return {
    ...pairs,
    matches: pairs.matches.filter((match) => match.id !== id),
    entries: pairs.entries.map((entry) => ({
      ...entry,
      rights: entry.rights.filter((right) => right !== id),
    })),
  };
}

/** The matches of `pairs` that belong to no entry. */
export function extrasOf({
  entries,
  matches,
}: DraftPairs): readonly DraftColumn[] {
  const taken = new Set(entries.flatMap(({ rights }) => rights));
  return matches.filter(({ id }) => !taken.has(id));
}

/** `pairs` with `entries`, and without the matches that only others had. */
export function withEntries(
  pairs: DraftPairs,
  entries: readonly DraftPair[],
): DraftPairs {
  const had = new Set(extrasOf(pairs).map(({ id }) => id));
  const after = { ...pairs, entries };
  const freed = extrasOf(after).filter(({ id }) => !had.has(id));
  return freed.reduce((rest, { id }) => withoutMatch(rest, id), after);
}

/** The pairs a new question starts with. */
export function emptyPairs(): DraftPairs {
  return withPair(withPair(withPair({ entries: [], matches: [], shown: [] })));
}

/** The pairs that are written, where one text on the right is one match. */
export function writtenPairs({
  entries,
  matches,
}: DraftPairs): Omit<DraftPairs, "shown"> {
  const byText = new Map<string, DraftColumn>();
  const merged = new Map<string, string>();
  for (const match of written(matches)) {
    const text = asRead(match.text);
    const same = byText.get(text) ?? match;
    byText.set(text, same);
    merged.set(match.id, same.id);
  }
  const whole = written(entries).map((entry) => ({
    ...entry,
    rights: [...new Set(entry.rights.flatMap((id) => merged.get(id) ?? []))],
  }));
  return {
    entries: whole,
    matches: withTimes(
      [...byText.values()],
      whole.flatMap(({ rights }) => rights),
    ),
  };
}

/** The matches of `pairs` that are written, as candidates find them. */
export function shownMatches(pairs: DraftPairs): readonly DraftColumn[] {
  return inOrder(writtenPairs(pairs).matches, pairs.shown);
}

/** What the pairs of `asked` lack. */
export function pairFaults(asked: Asked, place: Place): readonly Fault[] {
  const { pairs } = asked;
  const { entries, matches } = pairs;
  const whole = writtenPairs(pairs);
  const isEmpty = (id: string | undefined) =>
    isBlank(matches.find((match) => match.id === id)?.text ?? "");
  const faults: Fault[] = [];
  for (const { id, text, rights } of entries) {
    if (isBlank(text) && !rights.every(isEmpty)) {
      faults.push({ kind: "entry", at: place(`entry-${id}`) });
    }
    if (!isBlank(text) && rights.every(isEmpty)) {
      faults.push({ kind: "match", at: place(`match-${rights[0] ?? id}`) });
    }
  }
  // Pairs that share a match may all be written, and still lack a second one.
  const lacking = entries.find(({ text }) => isBlank(text)) ?? entries.at(-1);
  if (
    faults.length === 0 &&
    (whole.entries.length < 1 || whole.matches.length < 2)
  ) {
    faults.push({ kind: "pairs", at: place(`entry-${lacking?.id ?? ""}`) });
  }
  return [
    ...faults,
    ...lineFaults(entries, "entry", place),
    ...heldFaultsIn(matches, "match", place),
    ...chooseFaults(
      asked,
      // An entry takes one match where none has several right ones.
      whole.entries.length *
        (whole.entries.some(({ rights }) => rights.length > 1)
          ? whole.matches.length
          : 1),
      whole.entries.flatMap(({ rights }) => rights).length,
      place,
    ),
  ];
}

/** The members of the pairs of `asked`, which is whole. */
export function pairMembers(asked: Asked): object {
  return {
    as_pairs: true,
    columns: shownMatches(asked.pairs).map(columnOf),
    statements: writtenPairs(asked.pairs).entries.map((entry) => ({
      ...lineOf(entry),
      right: entry.rights,
    })),
    ...pointsForOf(asked),
    ...chooseMembers(asked),
  };
}

/** What a draft holds of the pairs of `question`. */
export function pairsOf({
  columns,
  statements,
  points_for: pointsFor = "all",
  choose,
}: Stated<"statements">): Partial<Asked> {
  return {
    pairs: {
      entries: statements.map(({ id, text, right }) => ({
        id,
        text,
        rights: right,
      })),
      matches: columns,
      shown: columns.map(({ id }) => id),
    },
    pointsFor,
    choose: chooseOf(choose),
  };
}
