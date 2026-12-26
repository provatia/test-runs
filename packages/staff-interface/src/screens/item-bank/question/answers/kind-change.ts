/** What is marked in a question, as its kind has it. */
import { withoutPlaces } from "../words.ts";
import type { Asked, Kind } from "./asked.ts";
import { rightOf } from "./gaps.ts";

/** What the text of a kind marks, if anything. */
export const MARKS: Readonly<Partial<Record<Kind, "gap" | "word">>> = {
  gaps: "gap",
  words: "word",
};

/**
 * What is right of the options of `asked` as the kind `kind`, for which one
 * is, or several may be: what was marked in the other kind, unless this one
 * had it marked before.
 */
function rightsAs({ right, rights }: Asked, kind: Kind): Partial<Asked> {
  if (right !== undefined && rights.includes(right)) {
    return {};
  }
  if (kind === "several_answers" && right !== undefined) {
    return { rights: [right] };
  }
  if (kind === "one_answer" && rights.length > 0) {
    return { right: rights.length === 1 ? rights[0] : undefined };
  }
  return {};
}

/** `asked` as the kind `kind`, whose text marks what that kind asks about. */
export function withKind(asked: Asked, kind: Kind): Partial<Asked> {
  const { text, gaps } = asked;
  const from = MARKS[asked.kind];
  const to = MARKS[kind];
  const plain =
    from === undefined
      ? text
      : withoutPlaces(text, from, (id) => rightOf(gaps, id));
  const marked = {
    ...asked.marked,
    ...(from === undefined ? {} : { [from]: { text, plain } }),
  };
  const before = to && marked[to];
  return {
    ...rightsAs(asked, kind),
    kind,
    marked,
    // A text that was written on meanwhile has its places marked anew.
    text: before?.plain === plain ? before.text : plain,
  };
}
