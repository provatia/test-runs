/**
 * What the page of a draft says of the candidates whose breaks may not fit
 * before the end for everyone, with the end that would be late enough
 * (`specs/platform/staff-interface` "Limit of breaks on the examination's
 * form"). It says how many, and never who.
 */
import type { Examination, ExaminationInFull } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { type Read, useOperation } from "../../api/operation.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import { Button, Notice } from "../../components/index.ts";
import { shownEnd } from "../../language/time.ts";
import { examinationsStrings } from "../../locales/examinations/strings.ts";
import { useLanguage } from "../../locales/localization.tsx";
import { Link } from "../../navigation/routing.tsx";
import { MINUTE_MILLISECONDS } from "../../time-units.ts";

/** The first whole minute from `instant` on, as an end is entered. */
function wholeMinute(instant: string): string {
  return new Date(
    Math.ceil(Date.parse(instant) / MINUTE_MILLISECONDS) * MINUTE_MILLISECONDS,
  ).toISOString();
}

/**
 * The notice of the draft `examination`, read as `read`: nothing when every
 * break fits, and that it could not be checked when the platform did not
 * answer with it. One who `changes` the examination is offered the later
 * end, or, without a limit of breaks, the way to state one.
 */
export function UnfitBreaksNotice({
  examination,
  read,
  changes,
  onLater,
}: {
  readonly examination: ExaminationInFull;
  readonly read: Read;
  readonly changes: boolean;
  /** Is told once the examination ends later, with its end in words. */
  readonly onLater: (end: string) => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const language = useLanguage();
  const moving = useOperation();
  const { id, ends_at: end, unfit_breaks: unfit } = examination;
  if (end === undefined || unfit?.entries === 0) {
    return null;
  }
  if (unfit === undefined) {
    return <Notice>{words.breaksUnchecked}</Notice>;
  }
  const said = words.breaksUnfit(unfit.entries, shownEnd(end, language));
  if (unfit.finishes_at === undefined) {
    return (
      <Notice>
        <p>
          {said} {words.breaksWithoutEnd}{" "}
          {changes ? (
            <Link to={`/examinations/${id}/settings`}>
              {words.changeSettings}
            </Link>
          ) : null}
        </p>
      </Notice>
    );
  }
  const later = wholeMinute(unfit.finishes_at);
  const shown = shownEnd(later, language);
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
        {said} {words.breaksFitBy(shown)}
      </p>
      {changes ? (
        <Button
          onPress={() => {
            // The operation shows a refusal, and never rejects.
            void move();
          }}
        >
          {words.endLater(shown)}
        </Button>
      ) : null}
      <RefusalNotice refusal={moving.refusal} />
    </Notice>
  );
}
