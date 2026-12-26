/** How many right answers a question has. */
import { markedPlacesOf } from "../words.ts";
import { type Asked, written } from "./asked.ts";
import { rightIn } from "./marked-words.ts";
import { rightOptions } from "./options.ts";
import { writtenPairs } from "./pairs.ts";
import { rightPlaces } from "./picture.ts";

/**
 * How many right answers `asked` has, those of its parts together: one of a
 * kind that has no more, such as an essay or an order.
 */
export function rightAnswers(asked: Asked): number {
  const { kind, text, statements, pairs, picture, parts = [] } = asked;
  switch (kind) {
    case "several_answers":
      return rightOptions(asked).length;
    case "statements":
      return written(statements).length;
    case "pairs":
      return writtenPairs(pairs).entries.flatMap(({ rights }) => rights).length;
    case "gaps":
      return markedPlacesOf(text, "gap").length;
    case "words":
      return rightIn(asked).length;
    case "places":
      return rightPlaces(picture).length;
    case "labels":
      return picture.places.length;
    case "parts":
      return parts.reduce((sum, part) => sum + rightAnswers(part), 0);
    default:
      return 1;
  }
}
