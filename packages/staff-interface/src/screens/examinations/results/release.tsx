/**
 * The release of the results of a closed examination, of every entry whose
 * results are final or of those chosen, which holds the others back. It cannot
 * be taken back, so its button names how many, asks once, saying what was
 * corrected since, whether a key may be wrong, whether the ranks are final, and
 * how many it leaves out, and releases those and none that became final since.
 */
import type { ReleaseCounts, Released } from "@provatia/platform-client";
import { type ReactNode, useRef } from "react";

import type { Operation } from "../../../api/operation.ts";
import { TextField } from "../../../components/index.ts";
import {
  type Confirmation,
  ConfirmedButton,
} from "../../../forms/confirmed-button.tsx";
import { headingAfter } from "../../../heading.ts";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { useToast } from "../../../toast.tsx";
import { partsOf } from "../named.ts";
import { countDoubted } from "./keys-to-check.tsx";
import { CorrectionsNotTakenOver } from "./not-taken-over.tsx";

/**
 * Whether `now` tells of no question corrected or annulled, and of no key in
 * doubt, that `told` does not.
 */
function isNothingNew(told: ReleaseCounts, now: ReleaseCounts): boolean {
  const named = new Set(
    told.corrected_content?.map((content) => JSON.stringify(content)),
  );
  return (
    countDoubted(now.keys_to_check) <= countDoubted(told.keys_to_check) &&
    (now.corrected_content ?? []).every((content) =>
      named.has(JSON.stringify(content)),
    )
  );
}

/** The button that releases the results of `entries` of the examination `id`. */
export function Release({
  id,
  title,
  entries,
  toHold,
  held,
  others,
  toRank,
  withIncidents,
  counted,
  isCounting,
  rescores,
  releasing,
  onAnswered,
}: {
  readonly id: string;
  /** The examination's title. */
  readonly title: string;
  readonly entries: readonly string[];
  /** Those that it holds back. */
  readonly toHold: readonly string[];
  /** Those that are held back until now. */
  readonly held: ReadonlySet<string>;
  /** How many besides both have results that are not released. */
  readonly others: number;
  /** How many results are still to be ranked, where candidates read ranks. */
  readonly toRank: number;
  /** Of how many of `entries` an incident is recorded. */
  readonly withIncidents: number;
  /** What was read of the release, as of what is corrected and not in force. */
  readonly counted: ReleaseCounts;
  /** Whether the answers are still being counted, by which keys are checked. */
  readonly isCounting: boolean;
  /** Whether the staff member may rescore. */
  readonly rescores: boolean;
  readonly releasing: Operation;
  /** Is told whether every request was carried out. */
  readonly onAnswered: (isWhole: boolean) => void;
}): ReactNode {
  const {
    examinations: shared,
    results: words,
    withdrawals: { reason: reasonLabel, reasonDescriptions },
  } = examinationsStrings.useStrings();
  const say = useToast();
  const reason = useRef("");
  const count = entries.length;
  const wereHeld = entries.filter((entry) => held.has(entry));
  const path = `/v1/examinations/${id}/release`;
  /** Holds back those of `toHold`, and returns whether that was carried out. */
  const hold = async () => {
    for (const part of partsOf(toHold)) {
      const answer = await releasing.send(
        "POST",
        `/v1/examinations/${id}/hold`,
        {
          body: {
            entries: part,
            reason: reason.current.trim() === "" ? undefined : reason.current,
          },
        },
      );
      if (answer === undefined) {
        return false;
      }
    }
    return true;
  };
  const release = async () => {
    const focusAfter = headingAfter();
    if (!(await hold())) {
      onAnswered(false);
      return;
    }
    let released = 0;
    let isWhole = true;
    const others = entries.filter((entry) => !held.has(entry));
    for (const body of [
      // One that a colleague has held back since is not released unseen.
      ...partsOf(others).map((part) => ({ entries: part, unless_held: true })),
      ...partsOf(wereHeld).map((part) => ({ entries: part })),
    ]) {
      const answer = await releasing.send<Released>("POST", path, { body });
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
  /** What is asked where `told` was read of the release. */
  const asking = (told: ReleaseCounts, isUnchecked: boolean): Confirmation => {
    const inDoubt = countDoubted(told.keys_to_check);
    return {
      title: words.releaseTitle(count, title),
      consequences: (
        <>
          <CorrectionsNotTakenOver
            examination={id}
            contents={told.corrected_content}
            rescores={rescores}
          />
          {isUnchecked ? (
            <p>{words.keysToCheck.unknown}</p>
          ) : inDoubt === 0 ? null : (
            <p>{shared.keysInDoubt(inDoubt)}.</p>
          )}
          {toRank === 0 ? null : <p>{words.releaseBeforeRanks(toRank)}</p>}
          <p>{words.releaseConsequences(others, withIncidents)}</p>
          {wereHeld.length === 0 ? null : (
            <p>{words.releasesHeld(wereHeld.length)}</p>
          )}
          {toHold.length === 0 ? null : (
            <>
              <p>{words.holdConsequences(toHold.length)}</p>
              <TextField
                label={reasonLabel}
                description={reasonDescriptions.withHeld}
                onChange={(typed) => {
                  reason.current = typed;
                }}
              />
            </>
          )}
        </>
      ),
      readAgain: async () => {
        const now = (await releasing.send<ReleaseCounts>("GET", path))?.value;
        return (
          now !== undefined &&
          (isNothingNew(told, now) ||
            asking(now, isUnchecked && !now.keys_counted))
        );
      },
    };
  };
  return count === 0 ? null : (
    <ConfirmedButton
      label={words.release(count)}
      variant="primary"
      confirmation={() => {
        reason.current = "";
        return asking(counted, isCounting);
      }}
      onConfirm={release}
    />
  );
}
