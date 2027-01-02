/**
 * What the page of an examination says of the candidates whom the end for
 * everyone may cut short in their additional time or breaks, with the end that
 * would be late enough (`specs/platform/staff-interface/examinations` "Limit of breaks
 * on the examination's form"). It says how many, and never who.
 */
import type { Examination, ExaminationInFull } from "@provatia/platform-client";
import type { ReactNode } from "react";

import type { Operation, Read } from "../../api/operation.ts";
import { Button, Notice } from "../../components/index.ts";
import { useLanguage } from "../../locales/localization.tsx";
import { examinationsStrings } from "../../locales/part-strings.ts";
import { Link } from "../../navigation/routing.tsx";
import { shownAt } from "../../time/shown.ts";
import { MINUTE_MILLISECONDS } from "../../time/units.ts";

/** The first whole minute from `instant` on, as an end is entered. */
function wholeMinute(instant: string): string {
  return new Date(
    Math.ceil(Date.parse(instant) / MINUTE_MILLISECONDS) * MINUTE_MILLISECONDS,
  ).toISOString();
}

/**
 * The notice of `examination`, which is not closed, read as `read`: nothing
 * when they fit. One who `changes` the examination is offered the later end, or, where
 * none is sure to do, the way to its settings, and is told that it could not be
 * checked when the platform did not answer with it.
 */
export function CutShortNotice({
  examination,
  read,
  moving,
  changes,
  onLater,
}: {
  readonly examination: ExaminationInFull;
  readonly read: Read;
  /** Moves the end, and is held by the page, which this notice may leave. */
  readonly moving: Operation;
  readonly changes: boolean;
  /** Is told once the examination ends later, with its end in words. */
  readonly onLater: (end: string) => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const language = useLanguage();
  const { id, ends_at: end, cut_short: cutShort } = examination;
  if (end === undefined || cutShort?.entries === 0) {
    return null;
  }
  if (cutShort === undefined) {
    return changes ? <Notice>{words.cutShortUnchecked}</Notice> : null;
  }
  const said = words.mayBeCutShort(cutShort.entries, shownAt(end, language));
  if (cutShort.finishes_at === undefined) {
    return (
      <Notice>
        <p>
          {said} {words.noEndSurelyDoes}{" "}
          {changes ? (
            <Link to={`/examinations/${id}/settings`}>
              {words.changeSettings}
            </Link>
          ) : null}
        </p>
      </Notice>
    );
  }
  const later = wholeMinute(cutShort.finishes_at);
  const shown = shownAt(later, language);
  const move = async () => {
    const moved = await moving.send<Examination>(
      "PATCH",
      `/v1/examinations/${id}`,
      {
        body: { ends_at: later },
        mediaType: "application/merge-patch+json",
        changes: read,
      },
    );
    if (moved !== undefined) {
      onLater(shown);
    }
  };
  return (
    <Notice>
      <p>
        {said} {words.wouldFinishBy(shown)}
      </p>
      {changes ? <Button onPress={move}>{words.endLater(shown)}</Button> : null}
    </Notice>
  );
}
