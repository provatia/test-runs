/**
 * What a text counts, and whose a list of keys is. Each part of a text may
 * count from 1, and one that asks to judge, to fill in, or to match holds no
 * question that can be read, but its keys look like those of questions. So all
 * that is counted is set down, and a list is of the one part that has all its
 * numbers, or of none.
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

/** The most parts of a text whose keys are read. */
const MAX_PARTS = 200;

/** What a text counts up, until it begins again. */
interface Part {
  /** The labels and the words of the lines before and between what it counts. */
  readonly places: Set<number | undefined>;
  readonly names: Set<string>;
  /** The question with each number, `undefined` for what is none. */
  readonly counted: Map<number, Reading | undefined>;
  /** Its last number. */
  last: number;
  /** Whether it holds a question. */
  isAsking: boolean;
}

/** What a text has counted up to a line. */
export interface Counted {
  readonly parts: Part[];
  /** How many of the parts stand before keys, if no question is behind them. */
  keyed?: number | undefined;
  /** The questions that no keys stand behind yet. */
  asked: Reading[];
  /** The lines since the last that was counted, or since the keys. */
  above: string[];
  /** The last item of a part that asks to match, 0 before its first. */
  item?: number | undefined;
}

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

/** Counts `number`, and the `question` that has it, if one does. */
function count(so: Counted, number: number, question?: Reading): void {
  let part = so.parts.at(-1);
  if (
    part === undefined ||
    number <= part.last ||
    so.parts.length === so.keyed
  ) {
    part = {
      places: new Set(),
      names: new Set(),
      counted: new Map(),
      last: 0,
      isAsking: false,
    };
    so.parts.push(part);
  }
  for (const line of so.above) {
    part.places.add(placeOf(line));
    part.names.add(saidBy(line));
  }
  part.counted.set(number, question);
  part.last = number;
  part.isAsking ||= question !== undefined;
  so.above = [];
}

/** Those of `lines` from the first on that asks to match. */
function fromMatching(lines: readonly string[]): readonly string[] {
  const at = lines.findIndex((line) => MATCHING.test(line));
  return at === -1 ? [] : lines.slice(at);
}

/**
 * Whether `reading`, which has something to choose from, asks about a list, has
 * an answer in one line, or options that name its numbers: it is a question,
 * even if it asks to match.
 */
function asksOnce({ number, text, answers, options }: Reading): boolean {
  return (
    (answers.length === 1 && answers[0] !== "") ||
    text.at(-1)?.endsWith("?") === true ||
    (number !== undefined &&
      options?.texts.some((option) => /\d/.test(option)) === true)
  );
}

/**
 * Counts `reading`, and sets down whether it is of a part that asks to match.
 * What has no options goes on up to the next number, over the next heading, so
 * its lines are counted too, and so are those of a part to match that stands
 * behind a model answer.
 */
export function countIn(so: Counted, reading: Reading): void {
  const { number, text, answers, explanation, hasUnread = false } = reading;
  const isChoice = isChosen(reading);
  if (isChoice || (number !== undefined && hasUnread)) {
    so.parts.splice(0, so.keyed ?? 0);
    so.keyed = undefined;
    so.asked.push(reading);
  }
  // The options of all items stand behind the last. With options of its own,
  // the first is a question as any other.
  const isItem =
    so.item !== undefined &&
    number !== undefined &&
    (isChoice
      ? so.item > 0 && number === so.item + 1
      : answers.length === 0 && explanation === undefined);
  const behind = fromMatching(answers);
  reading.isToMatch =
    isItem ||
    (!(isChoice && asksOnce(reading)) &&
      [...fromMatching(text), ...behind].some((line) => NUMBERED.test(line)));
  const isQuestion = isChoice && !reading.isToMatch;
  so.item = isItem ? number : undefined;
  if (number !== undefined) {
    count(so, number, isQuestion ? reading : undefined);
  }
  const lines = number === undefined ? text : text.slice(1);
  for (const line of isQuestion ? [] : [...lines, ...behind]) {
    const [, counted] = NUMBERED.exec(line) ?? [];
    if (counted !== undefined) {
      count(so, Number(counted));
      so.item = so.item === undefined ? undefined : Number(counted);
      continue;
    }
    so.above.push(line);
    if (MATCHING.test(line)) {
      so.item = 0;
    } else if (partOf(line) !== undefined || CAPITALS.test(line)) {
      so.item = so.item === 0 ? 0 : undefined;
    }
  }
  if (isChoice) {
    so.item = undefined;
  }
}

/**
 * Those of `parts` that the line `title` above keys names: none where it asks
 * to match, or its label names another than its words, and all of them where
 * it names none. Words alone name one where no other holds questions.
 */
function namedBy(title: string, parts: readonly Part[]): readonly Part[] {
  if (MATCHING.test(title)) {
    return [];
  }
  const [place, said] = [placeOf(title), saidBy(title)];
  const placed = parts.filter(
    ({ places }) => place !== undefined && places.has(place),
  );
  const spoken = parts.filter(({ names }) => said !== "" && names.has(said));
  if (placed.length > 0) {
    return spoken.length > 0
      ? placed.filter((part) => spoken.includes(part))
      : placed;
  }
  const isAlone = parts.filter(({ isAsking }) => isAsking).length === 1;
  return isAlone && spoken.length > 0 ? spoken : parts;
}

/** `keys` in lists, in each of which the numbers go up. */
function listsOf(keys: Keys["keys"]): readonly Keys["keys"][] {
  const lists: Keys["keys"][number][][] = [];
  let last = Infinity;
  for (const key of keys) {
    if (key.number <= last) {
      lists.push([]);
    }
    lists.at(-1)?.push(key);
    last = key.number;
  }
  return lists;
}

/**
 * Takes each of `keys`, which stand beneath `titles`, as the answer of its
 * question, and returns those of none. A list is of the one part that has all
 * its numbers, among those that the titles name. Where none has them all, and
 * the titles name none, it may run on through several: each key is then of the
 * question whose number is counted once.
 */
export function shareOut(
  so: Counted,
  keys: Keys["keys"],
  titles: readonly string[],
): Keys["keys"] {
  const { parts } = so;
  const above = [...so.above, ...titles];
  so.keyed = parts.length;
  so.asked = [];
  so.above = [];
  if (parts.length > MAX_PARTS) {
    return keys;
  }
  let named: readonly Part[] = parts;
  for (const title of above) {
    const those = new Set(namedBy(title, parts));
    named = named.filter((part) => those.has(part));
  }
  return listsOf(keys).flatMap((list, index) => {
    const titled = index === 0 ? named : parts;
    const whole = titled.filter(({ counted }) =>
      list.every(({ number }) => counted.has(number)),
    );
    const isOpen = whole.length === 0 && titled.length === parts.length;
    const of = isOpen ? parts : whole;
    return list.filter(({ number, stated }) => {
      const [part, ...others] = of.filter(({ counted }) => counted.has(number));
      const question =
        others.length > 0 ? undefined : part?.counted.get(number);
      question?.answers.push(stated);
      return question === undefined;
    });
  });
}

/** Whether `reading` is one line, and says what heads a part that is counted. */
export function headsAgain({ parts }: Counted, reading: Reading): boolean {
  const { number, text, ending } = reading;
  const [title = "", ...others] = text;
  const [place, said] = [placeOf(title), saidBy(title)];
  return (
    number === undefined &&
    !isChosen(reading) &&
    ending === undefined &&
    others.length === 0 &&
    (place !== undefined || said !== "") &&
    parts
      .slice(0, MAX_PARTS)
      .some(({ places, names }) => places.has(place) && names.has(said))
  );
}
