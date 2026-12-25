/** The places that the text of a question marks, as its kind has them. */
import { withoutPlaces } from "../words.ts";
import type { Asked, Kind } from "./asked.ts";
import { rightOf } from "./gaps.ts";

/** What the text of a kind marks, if anything. */
export const MARKS: Readonly<Partial<Record<Kind, "gap" | "word">>> = {
  gaps: "gap",
  words: "word",
};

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
    kind,
    marked,
    // A text that was written on meanwhile has its places marked anew.
    text: before?.plain === plain ? before.text : plain,
  };
}
