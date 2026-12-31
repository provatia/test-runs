/** Gaps in a text, filled from a list in each, from one bank, or by typing. */
import {
  isBlank,
  markedPlacesOf,
  markupOf,
  playsAfterPlace,
  wordsOf,
} from "../words.ts";
import {
  type Asked,
  type DraftGap,
  type DraftGaps,
  type Fault,
  inOrder,
  lineFaults,
  lineOf,
  MAX_PLACES,
  type Place,
  pointsForOf,
  type Stated,
  withDrawn,
  withOption,
  written,
} from "./asked.ts";
import { bankFaults, bankMember, bankOf, isInBank, withText } from "./bank.ts";
import { drawnIdentifier } from "./identifiers.ts";
import { acceptedAs, acceptedFaults, acceptedMembers } from "./typed.ts";

/** The characters for which a gap shows dashes, at most. */
const MAX_DASHES = 20;

/** The characters of a text as a reader tells them apart. */
const GRAPHEMES = new Intl.Segmenter(undefined, { granularity: "grapheme" });

/** The gaps of a text that has none yet. */
export const NO_GAPS: DraftGaps = {
  filled: "from_list",
  hasDashes: false,
  asked: {},
  bank: { words: [], shown: [] },
};

/** The choices of a gap, and the order in which candidates find them. */
type Choices = Pick<DraftGap, "choices" | "shown">;

/** `list` with an empty choice, whose `id` is none of `others`. */
function withEmpty(
  { choices, shown }: Choices,
  others: readonly (string | undefined)[] = [],
): Choices {
  const more = withOption(choices, others, drawnIdentifier);
  return { choices: more, shown: withDrawn(shown, more.at(-1)?.id ?? "") };
}

/** A gap in which the markup `text` is right. */
function newGap(text: string): DraftGap {
  const { choices, shown } = withEmpty(
    withEmpty(withEmpty({ choices: [], shown: [] })),
  );
  return {
    choices: choices.map((choice, index) =>
      index === 0 ? { ...choice, text } : choice,
    ),
    shown,
    right: choices[0]?.id,
    answer: "text",
    accepted: [wordsOf(text)],
  };
}

/** What a gap asks about which nothing is known. */
const UNKNOWN = newGap("");

/** What is asked in the gap `id` of `gaps`. */
export function gapOf({ asked }: DraftGaps, id: string): DraftGap {
  return asked[id] ?? UNKNOWN;
}

/** `gap` with an empty choice, whose `id` is none of `spent`. */
export function withChoice(
  gap: DraftGap,
  spent: readonly string[],
): Partial<DraftGap> {
  return withEmpty(gap, [gap.right, ...spent]);
}

/** `gaps` with `changed` of the gap `id`. */
export function withGap(
  gaps: DraftGaps,
  id: string,
  changed: Partial<DraftGap>,
): DraftGaps {
  const gap = { ...gapOf(gaps, id), ...changed };
  return { ...gaps, asked: { ...gaps.asked, [id]: gap } };
}

/**
 * The `id` of each gap that `gaps` has or had, and of each word that is right
 * in one, whether or not the bank still has it.
 */
export function namesInGaps({
  asked,
}: DraftGaps): readonly (string | undefined)[] {
  return Object.entries(asked).flatMap(([id, { word }]) => [id, word]);
}

/**
 * `gaps` with the gap `id` in the place of the words of the markup `text`,
 * which are right in it whatever way it is filled. A word this adds to the
 * bank has no `id` of `spent`.
 */
export function withGapFor(
  gaps: DraftGaps,
  id: string,
  text: string,
  spent: readonly string[] = [],
): DraftGaps {
  const { word, bank } = withText(gaps.bank, text, [
    ...namesInGaps(gaps),
    id,
    ...spent,
  ]);
  return withGap({ ...gaps, bank }, id, { ...newGap(text), word });
}

/** The markup of what is right in the gap `id` of `gaps`, empty for nothing. */
export function rightOf(gaps: DraftGaps, id: string): string {
  const { choices, right, word, accepted } = gapOf(gaps, id);
  switch (gaps.filled) {
    case "from_list":
      return choices.find((choice) => choice.id === right)?.text ?? "";
    case "from_bank":
      return gaps.bank.words.find((each) => each.id === word)?.text ?? "";
    case "typed":
      return markupOf(accepted[0] ?? "");
  }
}

/** The first answer that `gap` accepts, as it is saved, empty for none. */
function firstOf(gap: DraftGap): string {
  return acceptedMembers(gap).accepted[0] ?? "";
}

/**
 * The dashes that candidates see in `gap`: as many as were saved with its
 * first answer, and one for each character of another.
 */
export function dashesOf(gap: DraftGap): number {
  const first = firstOf(gap);
  return gap.dashes?.for === first
    ? gap.dashes.count
    : [...GRAPHEMES.segment(first)].length;
}

/** The place of what is asked in the gap `id`. */
export function placeInGap(place: Place, id: string): Place {
  return (name) => place(`gap-${id}-${name}`);
}

/** What the gap `id` of `gaps` lacks. */
export function gapFaults(
  gaps: DraftGaps,
  id: string,
  place: Place,
): readonly Fault[] {
  const gap = gapOf(gaps, id);
  const at = placeInGap(place, id);
  switch (gaps.filled) {
    case "from_list": {
      const { choices } = gap;
      const empty = choices.find((choice) => isBlank(choice.text));
      return [
        ...(isBlank(rightOf(gaps, id))
          ? [{ kind: "choice", at: at("choices") } as const]
          : written(choices).length < 2
            ? [
                {
                  kind: "choices",
                  at: at(`choice-${empty?.id ?? ""}`),
                } as const,
              ]
            : []),
        ...lineFaults(choices, "choice", at),
      ];
    }
    case "from_bank":
      return isInBank(gaps.bank, gap.word)
        ? []
        : [{ kind: "word", at: at("word") }];
    case "typed":
      return [
        ...acceptedFaults(gap, at),
        ...(gaps.hasDashes && dashesOf(gap) > MAX_DASHES
          ? [{ kind: "dashes", at: at("accepted-0") } as const]
          : []),
      ];
  }
}

/** What the gaps of `asked` lack, in the order of its text. */
export function gapsFaults(
  { gaps, text }: Asked,
  place: Place,
): readonly Fault[] {
  const places = markedPlacesOf(text, "gap");
  return [
    ...(places.length === 0
      ? [{ kind: "gaps", at: place("text") } as const]
      : []),
    ...(places.length > MAX_PLACES
      ? [{ kind: "manyGaps", at: place("text") } as const]
      : []),
    ...(gaps.filled === "from_bank" && playsAfterPlace(text)
      ? [{ kind: "playedLate", at: place("text") } as const]
      : []),
    ...(gaps.filled === "from_bank" && places.length > 0
      ? bankFaults(gaps.bank, place)
      : []),
    ...places.flatMap(({ id }) => gapFaults(gaps, id, place)),
  ];
}

/** The members of the gaps of `asked`, which is whole. */
export function gapsMembers(asked: Asked): object {
  const { gaps, text } = asked;
  const { filled, bank, hasDashes } = gaps;
  const all = markedPlacesOf(text, "gap").map(
    ({ id }) => [id, gapOf(gaps, id)] as const,
  );
  return {
    filled,
    ...(filled === "from_bank"
      ? bankMember(
          bank,
          all.map(([, { word }]) => word),
        )
      : {}),
    gaps: all.map(([id, gap]) => {
      switch (filled) {
        case "from_list":
          return {
            id,
            choices: inOrder(gap.choices, gap.shown).map(lineOf),
            right: gap.right,
          };
        case "from_bank":
          return { id, right: gap.word };
        case "typed": {
          const width = hasDashes ? dashesOf(gap) : gap.width;
          return {
            id,
            ...acceptedMembers(gap),
            ...(width === undefined ? {} : { width }),
          };
        }
      }
    }),
    ...(filled === "typed" && hasDashes ? { dashes: true } : {}),
    ...pointsForOf(asked),
  };
}

/** What a draft holds of the gaps of `question`. */
export function gapsOf(question: Stated<"gaps">): Partial<Asked> {
  const begun: DraftGaps = {
    ...NO_GAPS,
    filled: question.filled,
    ...(question.filled === "from_bank" ? { bank: bankOf(question.bank) } : {}),
    hasDashes: question.filled === "typed" && question.dashes === true,
  };
  /** The gaps with one that has the `text` as right, and what it states. */
  const add = (
    gaps: DraftGaps,
    id: string,
    text: string,
    stated: Partial<DraftGap>,
  ) => withGap(withGapFor(gaps, id, text), id, stated);
  let gaps = begun;
  switch (question.filled) {
    case "from_list":
      for (const { id, choices, right } of question.gaps) {
        const text = choices.find((choice) => choice.id === right)?.text ?? "";
        const shown = choices.map((choice) => choice.id);
        gaps = add(gaps, id, text, { choices, shown, right });
      }
      break;
    case "from_bank":
      for (const { id, right } of question.gaps) {
        const text = question.bank.find((word) => word.id === right)?.text;
        gaps = add(gaps, id, text ?? "", { word: right });
      }
      break;
    case "typed":
      for (const { id, answer, accepted: stored, width } of question.gaps) {
        const accepted = acceptedAs(answer, stored);
        const [first = ""] = accepted;
        gaps = add(gaps, id, markupOf(first), {
          answer,
          accepted,
          ...(gaps.hasDashes && width !== undefined
            ? { dashes: { count: width, for: first } }
            : { width }),
        });
      }
      break;
  }
  return { gaps, pointsFor: question.points_for ?? "all" };
}
