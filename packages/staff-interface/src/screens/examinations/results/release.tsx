/**
 * The release of the results of a closed examination, of every entry whose
 * results are final or of those chosen, which holds the others back. It cannot
 * be taken back, so its button names how many, asks once, saying what was
 * corrected since, whether a key may be wrong, whether the ranks are final, and
 * how many it leaves out, and releases those and none that became final since.
 */
import type { ReleaseCounts, Released } from "@provatia/platform-client";
import { type ReactNode, useRef } from "react";

import { request } from "../../../api/api.ts";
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

/** What the confirmation of a release tells, as it was read last. */
interface Told {
  /** What is corrected and not in force; absent where that is not known. */
  readonly corrected: ReleaseCounts["corrected_content"];
  /** How many keys are in doubt. */
  readonly inDoubt: number;
  /** Whether the answers are still being counted, by which keys are checked. */
  readonly isUnchecked: boolean;
  /** How many results are still to be ranked, where candidates read ranks. */
  readonly toRank: number;
  /** Those it releases of whom an incident is recorded. */
  readonly withIncidents: readonly string[];
  /** How many more have results that are not released. */
  readonly others: number;
}

/** Whether `now` tells of nothing against the release that `told` does not. */
function isNothingNew(told: Told, now: Told): boolean {
  const named = new Set(
    told.corrected?.map((content) => JSON.stringify(content)),
  );
  const noted = new Set(told.withIncidents);
  return (
    (now.corrected ?? []).every((content) =>
      named.has(JSON.stringify(content)),
    ) &&
    now.inDoubt <= told.inDoubt &&
    (told.isUnchecked || !now.isUnchecked) &&
    now.toRank <= told.toRank &&
    now.withIncidents.every((entry) => noted.has(entry))
  );
}

/** The button that releases the results of `entries` of the examination `id`. */
export function Release({
  id,
  title,
  entries,
  toHold,
  held,
  counted,
  isCounting,
  areRanksRead,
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
  /** What was read of the release. */
  readonly counted: ReleaseCounts;
  /** Whether the answers are still being counted, by which keys are checked. */
  readonly isCounting: boolean;
  /** Whether candidates read their ranks. */
  readonly areRanksRead: boolean;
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
  const toldOf = (counts: ReleaseCounts, isUnchecked: boolean): Told => {
    const taken = new Set(entries);
    const named = new Set([...entries, ...toHold]);
    const final = [...counts.releasable_entries, ...counts.held_entries];
    return {
      corrected: counts.corrected_content,
      inDoubt: countDoubted(counts.keys_to_check),
      isUnchecked,
      toRank: areRanksRead ? (counts.to_rank ?? 0) : 0,
      withIncidents: counts.releasable_with_incidents.filter((entry) =>
        taken.has(entry),
      ),
      others:
        final.filter((entry) => !named.has(entry)).length +
        (counts.held - counts.held_entries.length) +
        counts.not_final,
    };
  };
  /** What is asked where `counts` was read of the release. */
  const asking = (
    counts: ReleaseCounts,
    isUnchecked: boolean,
  ): Confirmation => {
    const told = toldOf(counts, isUnchecked);
    const { corrected, inDoubt, toRank, withIncidents, others } = told;
    return {
      title: words.releaseTitle(count, title),
      consequences: (
        <>
          <CorrectionsNotTakenOver
            examination={id}
            contents={corrected}
            rescores={rescores}
          />
          {isUnchecked ? (
            <p>{words.keysToCheck.unknown}</p>
          ) : inDoubt === 0 ? null : (
            <p>{shared.keysInDoubt(inDoubt)}.</p>
          )}
          {toRank === 0 ? null : <p>{words.releaseBeforeRanks(toRank)}</p>}
          <p>{words.releaseConsequences(others, withIncidents.length)}</p>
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
        const read = await request<ReleaseCounts>("GET", path);
        if (!read.ok) {
          return read;
        }
        const now = read.value;
        // Counted before and not now, they are counted again after a rescoring.
        const isCountedAnew =
          !now.keys_counted && (isUnchecked || counts.keys_counted);
        return (
          isNothingNew(told, toldOf(now, isCountedAnew)) ||
          asking(now, isCountedAnew)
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
