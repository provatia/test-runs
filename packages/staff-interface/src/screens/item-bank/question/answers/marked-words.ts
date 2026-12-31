/** Words of a text that candidates mark. */
import { markedPlacesOf, playsAfterPlace } from "../words.ts";
import {
  type Asked,
  type Fault,
  MAX_WORDS_TO_MARK,
  type Place,
  pointsForOf,
  type Stated,
} from "./asked.ts";
import { chooseFaults, chooseMembers, chooseOf } from "./choose.ts";

/** The `id` of each marked word of `asked` that is right, in its order. */
export function rightIn({ text, rightWords }: Asked): readonly string[] {
  return markedPlacesOf(text, "word")
    .map(({ id }) => id)
    .filter((id) => rightWords.includes(id));
}

/** What the marked words of `asked` lack. */
export function wordsFaults(asked: Asked, place: Place): readonly Fault[] {
  const marked = markedPlacesOf(asked.text, "word");
  const right = rightIn(asked);
  if (marked.length === 0) {
    return [{ kind: "marks", at: place("text") }];
  }
  return [
    ...(marked.length > MAX_WORDS_TO_MARK
      ? [{ kind: "manyWords", at: place("text") } as const]
      : []),
    ...(playsAfterPlace(asked.text)
      ? [{ kind: "playedLate", at: place("text") } as const]
      : []),
    ...(right.length === 0
      ? [{ kind: "rightWords", at: place("marked") } as const]
      : []),
    ...chooseFaults(asked, marked.length, right.length, place),
  ];
}

/** The members of the marked words of `asked`, which is whole. */
export function wordsMembers(asked: Asked): object {
  const right = rightIn(asked);
  return {
    right,
    ...pointsForOf(asked),
    ...chooseMembers(asked, right.length),
  };
}

/** What a draft holds of the marked words of `question`. */
export function markedWordsOf({
  right,
  points_for: pointsFor = "all",
  choose,
}: Stated<"words">): Partial<Asked> {
  return {
    rightWords: right,
    pointsFor,
    choose: chooseOf(choose),
  };
}
