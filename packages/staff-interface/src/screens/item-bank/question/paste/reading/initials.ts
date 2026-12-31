/**
 * Answers of one letter that may be the first letter of an option, as "B" and
 * "S" are beside "Benar" and "Salah", where the second is option B.
 */
import { lettersOf } from "../plain-question.ts";
import type { Block } from "./blocks.ts";
import { namesOf } from "./statement-table.ts";

type Asked = Extract<Block, { kind: "question" }>;

/** The two options whose first letters are answers of their own. */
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

/**
 * `blocks`, in which such an answer is right only where no other to the same
 * options is a first letter and the letter of none. Beside "Benar" and
 * "Salah", another must also show that the letters of options are meant.
 */
export function withoutInitials(blocks: readonly Block[]): readonly Block[] {
  const initials = new Set<Block>();
  const [byName, byLetter] = [new Set<string>(), new Set<string>()];
  for (const block of blocks) {
    if (block.kind !== "question") {
      continue;
    }
    const isOfOption = block.question.right.length > 0;
    if (mayBeInitial(block)) {
      initials.add(block);
      if (!isOfOption) {
        byName.add(optionsOf(block));
      }
    } else if (isOfOption) {
      byLetter.add(optionsOf(block));
    }
  }
  return blocks.map((block) => {
    if (block.kind !== "question" || !initials.has(block)) {
      return block;
    }
    const options = optionsOf(block);
    return byName.has(options) ||
      (TRUE_FALSE.test(options) && !byLetter.has(options))
      ? {
          ...block,
          question: { ...block.question, right: [] },
          unclear: block.letter,
        }
      : block;
  });
}
