/**
 * The release of the results of a closed examination, of every entry whose
 * results are final or of those chosen, which holds the others back. It cannot
 * be taken back, so its button names how many, asks once, saying what was
 * corrected since, whether a key may be wrong, whether the ranks are final, and
 * how many it leaves out, and releases those and none that became final since.
 */
import type { Entry, ReleaseCounts, Released } from "@provatia/platform-client";
import { type ReactNode, useRef } from "react";

import { request } from "../../../api/api.ts";
import type { Operation } from "../../../api/operation.ts";
import { TextField } from "../../../components/index.ts";
import {
  type Confirmation,
  ConfirmedButton,
} from "../../../forms/confirmed-button.tsx";
import { headingAfter } from "../../../heading.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { useToast } from "../../../toast.tsx";
import { nameOf } from "../invigilation/observation.ts";
import { partsOf } from "../named.ts";
import { countDoubted } from "./keys-to-check.tsx";
import { CorrectionsNotTakenOver } from "./not-taken-over.tsx";

/** How many of those left out since are named. Chosen. */
const NAMED = 10;

/** Those whom a release concerns. */
interface Chosen {
  /** Those it releases. */
  readonly entries: readonly string[];
  /** Those of them who are held back until now. */
  readonly wereHeld: readonly string[];
  /** Those it holds back. */
  readonly toHold: readonly string[];
}

/** Those of `chosen` of whom it can still be done, as `now` counts them. */
function stillOf(
  { entries, wereHeld, toHold }: Chosen,
  now: ReleaseCounts,
): Chosen {
  const releasable = new Set(now.releasable_entries);
  const unreleased = new Set([...releasable, ...now.held_entries]);
  const areHeld = new Set(wereHeld.filter((entry) => unreleased.has(entry)));
  return {
    entries: entries.filter(
      (entry) => releasable.has(entry) || areHeld.has(entry),
    ),
    wereHeld: [...areHeld],
    toHold: toHold.filter((entry) => unreleased.has(entry)),
  };
}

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
  /** Is told whether every request was carried out, and how many released. */
  readonly onAnswered: (isWhole: boolean, released: number) => void;
}): ReactNode {
  const {
    examinations: shared,
    results: words,
    absences,
    withdrawals: { reason: reasonLabel, reasonDescriptions },
  } = examinationsStrings.useStrings();
  const list = new Intl.ListFormat(useLanguage());
  const say = useToast();
  const reason = useRef("");
  const path = `/v1/examinations/${id}/release`;
  /**
   * Holds back `those`, and returns of how many that was carried out, and
   * whether of all.
   */
  const hold = async (those: readonly string[]) => {
    let count = 0;
    for (const part of partsOf(those)) {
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
        return { count, isWhole: false };
      }
      count += part.length;
    }
    return { count, isWhole: true };
  };
  const release = async (chosen: Chosen) => {
    const focusAfter = headingAfter();
    const holding = await hold(chosen.toHold);
    let { isWhole } = holding;
    let released = 0;
    const areHeld = new Set(chosen.wereHeld);
    const others = chosen.entries.filter((entry) => !areHeld.has(entry));
    for (const body of [
      // One that a colleague has held back since is not released unseen.
      ...partsOf(others).map((part) => ({ entries: part, unless_held: true })),
      ...partsOf(chosen.wereHeld).map((part) => ({ entries: part })),
    ]) {
      const answer = isWhole
        ? await releasing.send<Released>("POST", path, { body })
        : undefined;
      if (answer === undefined) {
        isWhole = false;
        break;
      }
      released += answer.value.released.length;
      say(words.releasedNow(released));
    }
    if (!isWhole && holding.count + released > 0) {
      // What was said before a refusal is said no longer.
      say(
        [
          ...(holding.count === 0 ? [] : [words.heldNow(holding.count)]),
          ...(released === 0 ? [] : [words.releasedNow(released)]),
        ].join(" "),
      );
    }
    onAnswered(isWhole, released);
    if (released > 0) {
      focusAfter();
    }
  };
  /**
   * The first of `gone` by name, each with what became of them since, as `now`
   * counts them, and how many more they are.
   */
  const namesOf = async (gone: readonly string[], now: ReleaseCounts) => {
    const isHeld = new Set(now.held_entries);
    const named = await Promise.all(
      gone.slice(0, NAMED).map(async (entry) => {
        const read = await request<Entry>(
          "GET",
          `/v1/examinations/${id}/entries/${entry}`,
        );
        if (!read.ok) {
          return [];
        }
        const became = isHeld.has(entry)
          ? "held"
          : read.value.state === "withdrawn"
            ? "withdrawn"
            : read.value.released_at === undefined
              ? "notFinal"
              : "released";
        return [`${nameOf(read.value)} (${words.became[became]})`];
      }),
    );
    const more = gone.length - NAMED;
    return list.format([
      ...named.flat(),
      ...(more > 0 && named.flat().length > 0 ? [absences.others(more)] : []),
    ]);
  };
  const toldOf = (
    { entries: those, toHold: others }: Chosen,
    counts: ReleaseCounts,
    isUnchecked: boolean,
  ): Told => {
    const taken = new Set(those);
    const named = new Set([...those, ...others]);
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
  /**
   * What is asked of `chosen` where `counts` was read of the release, once it
   * is said who is left out `since` it was asked before.
   */
  const asking = (
    chosen: Chosen,
    counts: ReleaseCounts,
    isUnchecked: boolean,
    since: readonly string[] = [],
  ): Confirmation => {
    const told = toldOf(chosen, counts, isUnchecked);
    const { corrected, inDoubt, toRank, withIncidents, others } = told;
    const { wereHeld } = chosen;
    const count = chosen.entries.length;
    return {
      title: words.releaseTitle(count, title),
      confirmLabel: words.release(count),
      onConfirm: () => release(chosen),
      consequences: (
        <>
          {since.map((said) => (
            <p key={said}>{said}</p>
          ))}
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
          {chosen.toHold.length === 0 ? null : (
            <>
              <p>{words.holdConsequences(chosen.toHold.length)}</p>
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
        const still = stillOf(chosen, now);
        const goneFrom = (
          before: readonly string[],
          left: readonly string[],
        ) => {
          const isLeft = new Set(left);
          return before.filter((entry) => !isLeft.has(entry));
        };
        const leftOut = goneFrom(chosen.entries, still.entries);
        const notHeld = goneFrom(chosen.toHold, still.toHold);
        // Where none is left to release, the platform's refusal says why.
        if (still.entries.length === 0) {
          return true;
        }
        if (leftOut.length + notHeld.length === 0) {
          return (
            isNothingNew(told, toldOf(chosen, now, isCountedAnew)) ||
            asking(chosen, now, isCountedAnew)
          );
        }
        return asking(still, now, isCountedAnew, [
          ...(leftOut.length === 0
            ? []
            : [
                words.leftOutSince(leftOut.length, await namesOf(leftOut, now)),
              ]),
          ...(notHeld.length === 0
            ? []
            : [
                words.notHeldSince(notHeld.length, await namesOf(notHeld, now)),
              ]),
        ]);
      },
    };
  };
  const chosen: Chosen = {
    entries,
    wereHeld: entries.filter((entry) => held.has(entry)),
    toHold,
  };
  return entries.length === 0 ? null : (
    <ConfirmedButton
      label={words.release(entries.length)}
      variant="primary"
      confirmation={() => {
        reason.current = "";
        return asking(chosen, counted, isCounting);
      }}
      onConfirm={() => release(chosen)}
    />
  );
}
