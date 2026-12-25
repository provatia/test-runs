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
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { useToast } from "../../../toast.tsx";
import { partsOf } from "../named.ts";

/** The button that releases the results of `entries` of the examination `id`. */
export function Release({
  id,
  title,
  entries,
  others,
  releasing,
  onAnswered,
}: {
  readonly id: string;
  /** The examination's title. */
  readonly title: string;
  readonly entries: readonly string[];
  /** How many others have results that are not released. */
  readonly others: number;
  readonly releasing: Operation;
  /** Is told whether any was released. */
  readonly onAnswered: (isReleased: boolean) => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const say = useToast();
  const count = entries.length;
  const release = async () => {
    let released = 0;
    for (const part of partsOf(entries)) {
      const answer = await releasing.send<Released>(
        "POST",
        `/v1/examinations/${id}/release`,
        { body: { entries: part } },
      );
      if (answer === undefined) {
        break;
      }
      released += answer.value.released.length;
      say(words.releasedNow(released));
    }
    onAnswered(released > 0);
  };
  return count === 0 ? null : (
    <ConfirmedButton
      label={words.release(count)}
      variant="primary"
      confirmation={{
        title: words.releaseTitle(count, title),
        consequences: words.releaseConsequences(others),
      }}
      onConfirm={() => {
        // The operation shows a refusal, and never rejects.
        void release();
      }}
    />
  );
}
