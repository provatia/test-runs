/**
 * What a snapshot says of the candidate's answers as a whole, which the
 * player tells in words, in its list of questions, and to its host.
 */
import type {
  ItemKey,
  QtiValue,
  ResponseId,
  Snapshot,
} from "@provatia/attempt-controller";
import type {
  AvailableMoves,
  SaveIndicatorState,
} from "@provatia/player-components";

/**
 * How many values `value` holds, as the kernel counts them: none where it is
 * NULL, as an empty string is too, alone and in a container
 * (interpretation INT-128 of the conformance suite). The fields of a record
 * say one answer.
 */
function valuesIn(value: QtiValue): number {
  return Object.values(
    "base" in value
      ? (value.base ?? {})
      : "list" in value
        ? (Object.values(value.list ?? {})[0] ?? [])
        : (value.record ?? []).slice(0, 1),
  ).filter((held) => held !== null && held !== "").length;
}

/** The markup last read, and the kind of the interaction of each response. */
let read: { markup: string; kinds: ReadonlyMap<string, string> } | undefined;

/** The kinds of interaction that ask nothing of the candidate by themselves. */
const BESIDE_A_QUESTION: ReadonlySet<string | undefined> = new Set([
  "media",
  "end-attempt",
]);

/** The kind of the interaction each response of `markup` is bound to. */
function interactionKinds(markup: string): ReadonlyMap<string, string> {
  if (read?.markup !== markup) {
    read = {
      markup,
      kinds: new Map(
        Array.from(
          markup.matchAll(
            /<qti-([a-z-]+)-interaction\b[^>]*?\sresponse-identifier="([^"]+)"/g,
          ),
          ([, kind = "", response = ""]) => [response, kind],
        ),
      ),
    };
  }
  return read.kinds;
}

/** Whether the item `markup` holds an interaction that asks for an answer. */
export function asksForAnswer(markup: string): boolean {
  return [...interactionKinds(markup).values()].some(
    (kind) => !BESIDE_A_QUESTION.has(kind),
  );
}

/**
 * Whether the candidate has answered the question on screen: as the kernel said
 * with the item, or by a response given since that it has not refused. One that
 * holds the default its author gave it, or is not touched, is no answer, and
 * nor is the count of plays of a recording or a hint asked for in an item that
 * holds an interaction of another kind (interpretation INT-100 of the
 * conformance suite). Of a question that may not be reviewed, the kernel gives
 * no response.
 */
function isAnswered({ item, responses, saves }: Snapshot): boolean {
  if (item === undefined) {
    return false;
  }
  const wasAnswered = item.moves.answered.includes(item.item);
  if (item.markup === undefined) {
    return wasAnswered;
  }
  const kinds = interactionKinds(item.markup);
  const asks = asksForAnswer(item.markup);
  return (Object.entries(responses) as [ResponseId, QtiValue][]).some(
    ([response, value]) =>
      !(asks && BESIDE_A_QUESTION.has(kinds.get(response))) &&
      valuesIn(value) > 0 &&
      (wasAnswered ||
        // A play is counted in its response, and given in no save.
        (saves[response] === undefined
          ? value !== item.responses[response]
          : saves[response] !== "refused")),
  );
}

/**
 * Where the answers of `snapshot` stand, for the save indicator, which tells
 * that they are saved only once the kernel has every one that the candidate
 * can still give: `isDelayed` is whether an interaction has one that it has not
 * reported, and `hasUnsaved` whether one shows an answer that it did not give.
 */
export function saveState(
  snapshot: Snapshot,
  { isDelayed, hasUnsaved }: { isDelayed: boolean; hasUnsaved: boolean },
): SaveIndicatorState | undefined {
  if (isDelayed) {
    return "saving";
  }
  if (
    hasUnsaved ||
    snapshot.unsentItems.length > 0 ||
    snapshot.refusedItems.length > 0 ||
    snapshot.hasUnstored
  ) {
    return "unsaved";
  }
  const saves = Object.values(snapshot.saves);
  if (snapshot.isHolding) {
    // The device has not said yet that it holds one just given.
    return snapshot.isConnected || saves.includes("accepted")
      ? "saving"
      : "kept";
  }
  return saves.includes("saved") || isAnswered(snapshot) ? "saved" : undefined;
}

/**
 * The items that are answered, among those the candidate may open and the one
 * on screen: as the kernel said with that one, whose own answer may have
 * changed since.
 */
export function answeredItems(snapshot: Snapshot): ItemKey[] {
  const { item } = snapshot;
  return item === undefined
    ? []
    : [
        ...item.moves.answered.filter((key) => key !== item.item),
        ...(isAnswered(snapshot) ? [item.item] : []),
      ];
}

/**
 * The questions of the items that stand for several, as the kernel gave them
 * with the item on screen, but for that one, while it is shown, whose answers
 * may have changed since: as many are answered as its interactions hold
 * values, once it is answered (interpretation INT-124 of the conformance
 * suite).
 */
export function questionsAnswered(
  snapshot: Snapshot,
): AvailableMoves["questions"] {
  const { item, responses } = snapshot;
  const own = item?.moves.questions?.[item.item];
  if (item?.markup === undefined || own === undefined) {
    return item?.moves.questions;
  }
  let values = 0;
  if (isAnswered(snapshot)) {
    for (const [response, kind] of interactionKinds(item.markup)) {
      const value = responses[response as ResponseId];
      if (!BESIDE_A_QUESTION.has(kind) && value !== undefined) {
        values += valuesIn(value);
      }
    }
  }
  return {
    ...item.moves.questions,
    [item.item]: { ...own, answered: Math.min(values, own.count) },
  };
}

/**
 * Whether the question on screen can still be answered, and is not: an item
 * that stands for no question has no number.
 */
export function isUnanswered(snapshot: Snapshot): boolean {
  return (
    snapshot.item?.item_state === "interacting" &&
    snapshot.item.number !== undefined &&
    Object.keys(snapshot.responses).length > 0 &&
    !isAnswered(snapshot)
  );
}

/**
 * Whether the next move passes over the question on screen for good: it is in
 * a part navigated in linear mode, can be answered, and is not. Where the
 * kernel holds the move back until it is answered, nothing is passed over.
 */
export function isPassedOver(snapshot: Snapshot): boolean {
  const { item } = snapshot;
  return (
    item?.moves.items.length === 0 &&
    !item.moves.next_needs_response &&
    isUnanswered(snapshot)
  );
}

/**
 * Whether the question on screen is handed in and may not be reviewed: the
 * kernel then gives nothing of it.
 */
export function isHandedIn(snapshot: Snapshot | undefined): boolean {
  return snapshot?.item !== undefined && snapshot.item.markup === undefined;
}

/** Whether the kernel took every answer given before the attempt ended. */
export function isAllSaved({ isHolding, hasRefused }: Snapshot): boolean {
  return !isHolding && !hasRefused;
}

/**
 * The labels of the choices chosen in the items that have them, by key, as
 * the kernel gave them: those of the question on screen only while the kernel
 * has saved every answer given to it, so that a label never shows an answer
 * the candidate has since changed.
 */
export function chosenLabels({
  item,
  saves,
}: Snapshot): Readonly<Record<string, readonly string[]>> {
  if (item === undefined) {
    return {};
  }
  const { [item.item]: own, ...others } = item.moves.chosen_labels;
  return own === undefined ||
    Object.values(saves).some((state) => state !== "saved")
    ? others
    : { ...others, [item.item]: own };
}
