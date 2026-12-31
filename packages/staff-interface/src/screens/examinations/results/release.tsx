/**
 * The release of the results of a closed examination, of every entry whose
 * results are final or of those chosen. It cannot be taken back, so its button
 * names how many, asks once, saying what was corrected since, whether a key may
 * be wrong, whether the ranks are final, and how many it leaves out, and
 * releases those and none that became final since.
 */
import type { NotTakenOver, Released } from "@provatia/platform-client";
import type { ReactNode } from "react";

import type { Operation } from "../../../api/operation.ts";
import { ConfirmedButton } from "../../../forms/confirmed-button.tsx";
import { headingAfter } from "../../../heading.ts";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { useToast } from "../../../toast.tsx";
import { partsOf } from "../named.ts";
import { CorrectionsNotTakenOver } from "./not-taken-over.tsx";

/** The button that releases the results of `entries` of the examination `id`. */
export function Release({
  id,
  title,
  entries,
  others,
  toRank,
  withIncidents,
  corrected,
  isCounting,
  inDoubt,
  rescores,
  releasing,
  onAnswered,
}: {
  readonly id: string;
  /** The examination's title. */
  readonly title: string;
  readonly entries: readonly string[];
  /** How many others have results that are not released. */
  readonly others: number;
  /** How many results are still to be ranked, where candidates read ranks. */
  readonly toRank: number;
  /** Of how many of `entries` an incident is recorded. */
  readonly withIncidents: number;
  /** What was corrected and is not in force, where that could be checked. */
  readonly corrected: readonly NotTakenOver[] | undefined;
  /** Whether the answers are still being counted, by which keys are checked. */
  readonly isCounting: boolean;
  /** How many keys are in doubt. */
  readonly inDoubt: number;
  /** Whether the staff member may rescore. */
  readonly rescores: boolean;
  readonly releasing: Operation;
  /** Is told whether every request for `entries` was carried out. */
  readonly onAnswered: (isWhole: boolean) => void;
}): ReactNode {
  const { examinations: shared, results: words } =
    examinationsStrings.useStrings();
  const say = useToast();
  const count = entries.length;
  const release = async () => {
    const focusAfter = headingAfter();
    let released = 0;
    let isWhole = true;
    for (const part of partsOf(entries)) {
      const answer = await releasing.send<Released>(
        "POST",
        `/v1/examinations/${id}/release`,
        { body: { entries: part } },
      );
      if (answer === undefined) {
        isWhole = false;
        break;
      }
      released += answer.value.released.length;
      say(words.releasedNow(released));
    }
    onAnswered(isWhole);
    if (released > 0) {
      focusAfter();
    }
  };
  return count === 0 ? null : (
    <ConfirmedButton
      label={words.release(count)}
      variant="primary"
      confirmation={{
        title: words.releaseTitle(count, title),
        consequences: (
          <>
            <CorrectionsNotTakenOver
              examination={id}
              contents={corrected}
              rescores={rescores}
            />
            {isCounting ? (
              <p>{words.keysToCheck.unknown}</p>
            ) : inDoubt === 0 ? null : (
              <p>{shared.keysInDoubt(inDoubt)}.</p>
            )}
            {toRank === 0 ? null : <p>{words.releaseBeforeRanks(toRank)}</p>}
            <p>{words.releaseConsequences(others, withIncidents)}</p>
          </>
        ),
      }}
      onConfirm={release}
    />
  );
}
