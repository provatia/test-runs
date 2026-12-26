/** Words that candidates put in gaps, or on the places of a picture. */
import { isBlank } from "../words.ts";
import {
  asRead,
  type DraftBank,
  type DraftColumn,
  type Fault,
  inOrder,
  lineFaults,
  lineOf,
  type Place,
  withDrawn,
  withTimes,
  written,
} from "./asked.ts";
import { drawnIdentifier } from "./identifiers.ts";

/** The most words of a bank that the platform takes. */
export const MAX_WORDS = 40;

/** A bank as the API gives it. */
type Stated = readonly {
  readonly id: string;
  readonly text: string;
  readonly uses?: number;
}[];

/** `bank` with an empty word, whose `id` is none of `others`. */
export function withWord(
  { words, shown }: DraftBank,
  others: readonly (string | undefined)[],
): DraftBank {
  const id = drawnIdentifier([...words.map((word) => word.id), ...others]);
  return {
    words: [...words, { id, text: "", takes: 1 }],
    shown: withDrawn(shown, id),
  };
}

/**
 * The `id` of the word of `bank` that says `text`, `undefined` for a blank
 * one, and the bank, which has the word if it had none that says it, under an
 * `id` that is none of `others`.
 */
export function withText(
  bank: DraftBank,
  text: string,
  others: readonly (string | undefined)[],
): { readonly word: string | undefined; readonly bank: DraftBank } {
  if (isBlank(text)) {
    return { word: undefined, bank };
  }
  const same = bank.words.find((word) => asRead(word.text) === asRead(text));
  if (same !== undefined) {
    return { word: same.id, bank };
  }
  const { words, shown } = withWord(bank, others);
  const at = words.length - 1;
  const id = words[at]?.id ?? "";
  return {
    word: id,
    bank: { words: words.with(at, { id, text, takes: 1 }), shown },
  };
}

/** The words of `bank` that are written, as candidates find them. */
export function shownWords({
  words,
  shown,
}: DraftBank): readonly DraftColumn[] {
  return inOrder(words, shown);
}

/** What `bank` lacks. */
export function bankFaults(bank: DraftBank, place: Place): readonly Fault[] {
  return [
    ...(written(bank.words).length < 2
      ? [{ kind: "bank", at: place("bank") } as const]
      : []),
    ...lineFaults(bank.words, "word", place, "twinWord"),
  ];
}

/** Whether `id` names a word of `bank` that is written. */
export function isInBank(
  { words }: DraftBank,
  id: string | undefined,
): boolean {
  return written(words).some((word) => word.id === id);
}

/** The member of `bank`, whose words `rights` are right, each once a place. */
export function bankMember(
  bank: DraftBank,
  rights: readonly (string | undefined)[],
): object {
  return {
    bank: withTimes(shownWords(bank), rights).map(({ takes, ...word }) => ({
      ...lineOf(word),
      ...(takes === undefined ? {} : { uses: takes }),
    })),
  };
}

/** What a draft holds of the bank `words`. */
export function bankOf(words: Stated): DraftBank {
  return {
    words: words.map(({ id, text, uses }) => ({ id, text, takes: uses })),
    shown: words.map(({ id }) => id),
  };
}
