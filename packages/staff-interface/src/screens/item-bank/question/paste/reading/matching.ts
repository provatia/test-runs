/**
 * The parts of a text that ask to match things. None is a question that can be
 * read, but its items are counted as questions are. So in a text with such a
 * part, a key may be of an item as of a question, and is the answer of the
 * question only where the heading above it, or its number, leaves no doubt.
 */
import type { Reading } from "./beginnings.ts";
import { isChosen } from "./blocks.ts";
import { type Keys, nameOf, partOf } from "./keys.ts";
import { NUMBERED } from "./options.ts";

/** What heads a part that asks to match, or the keys of one. */
const MATCHING =
  /(?<!\p{L})(?:(?:men)?jodoh|(?:pasang|(?:men)?cocok|hubung)kan|matching|match\s+(?:each|the)\s)/iu;

/** The label of a part, such as `B.`, `II.`, or `Bagian 2:`. */
const LABEL =
  /^(?:(?:bagian|part|section)\s+([\p{L}\p{N}]+)|\(?([a-z]|[ivx]+)[.)])/iu;

/** A heading in capital letters, such as `PILIHAN GANDA`. */
const CAPITALS = /^[^\p{Ll}]*\p{Lu}{2}[^\p{Ll}]*$/u;

/** The Roman numbers that label parts. */
const ROMANS = ["i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x"];

/** Which part of a text `words` label, from 1 on, whatever counts them. */
function placeOf(words: string): number | undefined {
  const [, named, alone] = LABEL.exec(words) ?? [];
  const label = (named ?? alone)?.toLowerCase();
  if (label === undefined || /^\d/.test(label)) {
    return label === undefined ? undefined : Number.parseInt(label, 10);
  }
  const roman = ROMANS.indexOf(label) + 1;
  return roman > 0 ? roman : label.charCodeAt(0) - 96;
}

/** What `words` say behind their label. */
function saidBy(words: string): string {
  return nameOf(words.replace(LABEL, ""));
}

/** Whether one of `lines` asks to match. */
export function asksToMatch(lines: readonly string[]): boolean {
  return lines.some((line) => MATCHING.test(line));
}

/** Whether `words` head a part of a text. */
function headsPart(words: string): boolean {
  return (
    partOf(words) !== undefined || asksToMatch([words]) || CAPITALS.test(words)
  );
}

/** Those of `lines` from the first on that asks to match. */
function fromMatching(lines: readonly string[]): readonly string[] {
  const at = lines.findIndex((line) => MATCHING.test(line));
  return at === -1 ? [] : lines.slice(at);
}

/**
 * Whether `reading` may be an item to match in a text without headings that
 * tell its parts apart: it has nothing to choose from, no answer, and no line
 * that ends as a question or a sentence does.
 */
function mayBeItem(reading: Reading): boolean {
  const { text, answers, explanation, hasUnread = false } = reading;
  return (
    !isChosen(reading) &&
    !hasUnread &&
    answers.length === 0 &&
    explanation === undefined &&
    !text.some((line) => /(?<!\.)[.?!]$/.test(line))
  );
}

/** The part of a text that what is read stands in. */
export interface Part {
  /** The lines that head it. */
  readonly heading: readonly string[];
  /** The number of its last item, 0 before the first, if it asks to match. */
  readonly last?: number | undefined;
  /** Whether another heading stands before its own. */
  readonly isParted?: boolean;
}

/**
 * Sets down the heading of `reading`, the next that is read in `part`, and the
 * numbers of its items if it is of a part that asks to match; and returns the
 * part that what follows it stands in.
 */
export function placeIn(part: Part, reading: Reading): Part {
  const { number, text, answers, explanation } = reading;
  let { heading, last, isParted = false } = part;
  const items: number[] = [];
  const isEnd = isChosen(reading);
  if (number !== undefined && last !== undefined) {
    // The options of all items stand behind the last. With options of its own,
    // the first is a question as any other.
    if (
      isEnd
        ? last > 0 && number === last + 1
        : answers.length === 0 && explanation === undefined
    ) {
      items.push(number);
      last = number;
    } else {
      last = undefined;
    }
  }
  reading.heading = heading;
  let lines: string[] | undefined;
  // What has no options goes on up to the next number, over the next heading,
  // and so does a model answer. A list is of a question that asks about it, has
  // an answer in one line, or has options that name its numbers.
  const below = number === undefined ? text : text.slice(1);
  const isOfQuestion =
    isEnd &&
    ((answers.length === 1 && answers[0] !== "") ||
      text.at(-1)?.endsWith("?") === true ||
      (number !== undefined &&
        reading.options?.texts.some((option) => /\d/.test(option)) === true));
  const own = isEnd && number !== undefined ? fromMatching(below) : below;
  for (const line of [...(isOfQuestion ? [] : own), ...fromMatching(answers)]) {
    const [, counted] = NUMBERED.exec(line) ?? [];
    if (counted === undefined && headsPart(line)) {
      if (lines === undefined) {
        isParted ||= heading.length > 0;
        lines = [];
        heading = lines;
        last = undefined;
      }
      lines.push(line);
      last = asksToMatch([line]) ? 0 : last;
    } else {
      lines = undefined;
      if (counted !== undefined && last !== undefined) {
        reading.heading = items.length === 0 ? heading : reading.heading;
        last = Number(counted);
        items.push(last);
      }
    }
  }
  if (
    number !== undefined &&
    items.length === 0 &&
    !part.isParted &&
    mayBeItem(reading)
  ) {
    items.push(number);
  }
  if (items.length > 0) {
    reading.items = items;
  }
  return { heading, last: isEnd ? undefined : last, isParted };
}

/** The lines that head a part, one list for all that stands in it. */
type Heading = Part["heading"];

/**
 * Those of `headings` that the line `title` above keys names; none where it
 * asks to match, or its label names another than its words; and all of them
 * where it names none. Words alone name one where the questions are `ofOne`.
 */
function namedBy(
  title: string,
  headings: readonly Heading[],
  ofOne: boolean,
): readonly Heading[] {
  if (asksToMatch([title])) {
    return [];
  }
  const [place, said] = [placeOf(title), saidBy(title)];
  const placed = headings.filter(
    (heading) =>
      place !== undefined && heading.some((line) => placeOf(line) === place),
  );
  const spoken = headings.filter(
    (heading) => said !== "" && heading.some((line) => saidBy(line) === said),
  );
  if (placed.length > 0 && spoken.length > 0) {
    return placed.filter((heading) => spoken.includes(heading));
  }
  if (placed.length > 0) {
    return placed;
  }
  return spoken.length > 0 && ofOne ? spoken : headings;
}

/** The headings of the parts that `asked` stand in. */
function headingsOf(asked: readonly Reading[]): readonly Heading[] {
  return [
    ...new Set(asked.flatMap(({ heading }) => (heading ? [heading] : []))),
  ];
}

/**
 * Which questions of `asked` the first of `keys` are of, those that count on
 * from it, and the others: beneath `titles`, in a text that asks to match. They
 * are of none where a question and an item have the number of one of them.
 */
export function sharedOut(
  keys: Keys["keys"],
  titles: readonly string[],
  asked: readonly Reading[],
): {
  readonly of: readonly Reading[];
  readonly counted: Keys["keys"];
  readonly others: Keys["keys"];
} {
  const again = keys.findIndex(
    ({ number }, index) => number <= (keys[index - 1]?.number ?? 0),
  );
  const end = again === -1 ? keys.length : again;
  const counted = keys.slice(0, end);
  const questions = asked.filter((each) => each.items === undefined);
  const ofOne = headingsOf(questions).length === 1;
  const named = new Set<Heading | undefined>(
    titles.reduce(
      (left, title) => namedBy(title, left, ofOne),
      headingsOf(asked),
    ),
  );
  const items = new Set(
    asked.flatMap((each) =>
      named.has(each.heading) ? (each.items ?? []) : [],
    ),
  );
  const of = questions.filter((each) => named.has(each.heading));
  const numbers = new Set(of.map((each) => each.number));
  const isOfItems = counted.some(
    ({ number }) => items.has(number) && numbers.has(number),
  );
  return { of: isOfItems ? [] : of, counted, others: keys.slice(end) };
}
