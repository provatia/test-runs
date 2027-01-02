/**
 * Answers of one letter that may be the first letter of an option, as "B" and
 * "S" are beside "Benar" and "Salah", where the second is option B.
 */
import { lettersOf } from "../plain-question.ts";
import type { Block } from "./blocks.ts";
import { namesOf } from "./statement-table.ts";

type Asked = Extract<Block, { kind: "question" }>;

/** The two options whose first letters are often answers, of one question too. */
const TRUE_FALSE = /^(?:benar|betul)\tsalah$/;

/** The words of the options of `block`, which others may share. */
function optionsOf({ question }: Asked): string {
  return question.options
    .map(({ text }) => lettersOf(text).toLowerCase())
    .join("\t");
}

/** Whether the answer is one letter, with which another option begins. */
function mayBeInitial({ letter, question }: Asked): boolean {
  if (letter === undefined) {
    return false;
  }
  const named = namesOf(question.options.map(({ text }) => text));
  const own = question.options.findIndex(({ id }) => id === letter);
  return named.get(letter.toLowerCase())?.some((at) => at !== own) === true;
}

/** Whether the answer is one letter, and the words of another option. */
function mayBeWords({ letter, question }: Asked): boolean {
  return question.options.some(
    ({ id, text }) => id !== letter && lettersOf(text).toUpperCase() === letter,
  );
}

/** What is known of the sheet that questions stand in. */
interface Sheet {
  /** Whether an answer in it is the name of an option. */
  readonly areByName: boolean;
}

/**
 * `blocks`, in which such an answer is right only where no other to the same
 * options is a first letter and the letter of none. Beside "Benar" and
 * "Salah", another must also show that the letters of options are meant, and
 * so it must in a `sheet` where several questions share their options, as
 * those of a scale do: there no letter stands beside an option. Where the
 * answer is all that another option says, as "A" is of a blood group, any
 * answer in the sheet may show it. None is right in a sheet that has the name
 * of an option for an answer.
 */
export function withoutInitials(
  blocks: readonly Block[],
  sheet?: Sheet,
): readonly Block[] {
  const initials = new Set<Block>();
  const [byName, byLetter] = [new Set<string>(), new Set<string>()];
  /** The question that has these options first. */
  const first = new Map<string, string>();
  const shared = new Set<string>();
  for (const block of blocks) {
    if (block.kind !== "question") {
      continue;
    }
    const options = optionsOf(block);
    const { right, text } = block.question;
    if (mayBeInitial(block)) {
      initials.add(block);
      if (right.length === 0) {
        byName.add(options);
      }
    } else if (right.length > 0) {
      byLetter.add(options);
    }
    if ((first.get(options) ?? text) !== text) {
      shared.add(options);
    }
    first.set(options, text);
  }
  return blocks.map((block) => {
    if (block.kind !== "question" || !initials.has(block)) {
      return block;
    }
    const options = optionsOf(block);
    return sheet?.areByName === true ||
      byName.has(options) ||
      (!byLetter.has(options) &&
        ((sheet !== undefined &&
          (shared.has(options) ||
            (byLetter.size === 0 && mayBeWords(block)))) ||
          TRUE_FALSE.test(options)))
      ? {
          ...block,
          question: { ...block.question, right: [] },
          unclear: block.letter,
        }
      : block;
  });
}
