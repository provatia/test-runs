/**
 * The release of the results of a closed examination, of every entry whose
 * results are final or of those chosen. It is never withdrawn, so its button
 * names how many, asks once, saying how many it leaves out, and releases
 * those and none that became final since.
 */
import type { Released } from "@provatia/platform-client";
import type { ReactNode } from "react";

import type { Operation } from "../../../api/operation.ts";
import { ConfirmedButton } from "../../../forms/confirmed-button.tsx";
import { headingAfter } from "../../../heading.ts";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { useToast } from "../../../toast.tsx";
import { partsOf } from "../named.ts";

/** The button that releases the results of `entries` of the examination `id`. */
export function Release({
  id,
  title,
  entries,
  others,
  withIncidents,
  releasing,
  onAnswered,
}: {
  readonly id: string;
  /** The examination's title. */
  readonly title: string;
  readonly entries: readonly string[];
  /** How many others have results that are not released. */
  readonly others: number;
  /** Of how many of `entries` an incident is recorded. */
  readonly withIncidents: number;
  readonly releasing: Operation;
  /** Is told whether every request for `entries` was carried out. */
  readonly onAnswered: (isWhole: boolean) => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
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
        consequences: words.releaseConsequences(others, withIncidents),
      }}
      onConfirm={release}
    />
  );
}
