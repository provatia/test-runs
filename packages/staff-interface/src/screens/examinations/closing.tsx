/**
 * The close of an examination, which says to how many it does what, and who
 * keeps one open that nobody can start any more.
 */
import type {
  ExaminationInFull,
  ObservationCounts,
} from "@provatia/platform-client";
import type { ComponentProps, ReactNode } from "react";

import { useLoaded } from "../../api/loading.ts";
import type { Operation } from "../../api/operation.ts";
import { ConfirmedButton } from "../../forms/confirmed-button.tsx";
import { examinationsStrings } from "../../locales/part-strings.ts";
import { ActionLink } from "../../navigation/routing.tsx";
import { OBSERVED_AFTER_MILLISECONDS } from "./invigilation/observation.ts";
import { comingLater } from "./rooms/rooms.ts";

/** How many candidates of the examination `id` stand each way, followed. */
function useCounts(id: string): ObservationCounts | undefined {
  return useLoaded<ObservationCounts>(
    `/v1/examinations/${id}/observation/counts`,
    { isAside: true, followedAfter: OBSERVED_AFTER_MILLISECONDS },
  ).value;
}

/** How many of `counts` have the test open, whatever keeps them from writing. */
function openIn(counts: ObservationCounts): number {
  return (
    counts.writing +
    counts.on_break +
    counts.cut_off +
    counts.awaiting_engine +
    counts.waiting_to_go_on +
    counts.suspended
  );
}

/**
 * What the close of `examination` does, to how many at this moment: whoever
 * has the test open, and whoever may still start it, now or later.
 */
function CloseConsequences({
  examination,
}: {
  readonly examination: ExaminationInFull;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const counts = useCounts(examination.id);
  const starting =
    counts === undefined
      ? 0
      : counts.still_to_come +
        counts.waiting -
        counts.waiting_to_go_on +
        counts.not_started +
        counts.may_start_again +
        comingLater(examination);
  return (
    <>
      <p role="status">
        {words.closeEnds(counts && openIn(counts))}
        {starting === 0 ? null : ` ${words.closeKeepsOut(starting)}`}
      </p>
      <p>{words.closeConsequences}</p>
    </>
  );
}

/** How an examination is closed. */
export interface Closing {
  /** The request, whose refusal the page shows. */
  readonly closing: Operation;
  readonly onClosed: () => void;
}

/** What a confirmed button that closes `examination` says, asks, and does. */
export function useClose(
  examination: ExaminationInFull,
  { closing, onClosed }: Closing,
): Pick<
  ComponentProps<typeof ConfirmedButton>,
  "label" | "confirmation" | "onConfirm"
> {
  const words = examinationsStrings.useStrings().examinations;
  const { id, title } = examination;
  return {
    label: words.close,
    confirmation: {
      title: words.closeTitle(title),
      consequences: <CloseConsequences examination={examination} />,
    },
    onConfirm: async () => {
      const closed = await closing.send("POST", `/v1/examinations/${id}/close`);
      if (closed !== undefined) {
        onClosed();
      }
    },
  };
}

/**
 * How many still take `examination`, which nobody can start any more, and what
 * is to be done: its close where no time ends it for those who write, and its
 * invigilation otherwise.
 */
export function StillTaking({
  examination,
  mayClose,
  ...closing
}: Closing & {
  readonly examination: ExaminationInFull;
  readonly mayClose: boolean;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const { id, ends_at: end } = examination;
  const counts = useCounts(id);
  const close = useClose(examination, closing);
  if (counts === undefined || openIn(counts) === 0) {
    return null;
  }
  const isEndless =
    end === undefined &&
    counts.writing + counts.cut_off + counts.awaiting_engine > 0 &&
    counts.longest_remaining_seconds === undefined;
  return (
    <>
      <p role="status" className="staff-said">
        {words.stillTaking(openIn(counts), isEndless)}
      </p>
      {isEndless && mayClose ? (
        <ConfirmedButton variant="primary" {...close} />
      ) : (
        <ActionLink to={`/examinations/${id}/invigilation`} variant="primary">
          {words.openInvigilation}
        </ActionLink>
      )}
    </>
  );
}
