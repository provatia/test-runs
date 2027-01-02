/**
 * Who holds back a result that is not released, since when, and why
 * (`specs/platform/staff-interface/results` "Results held back are said").
 */
import type { ResultsOfEntry } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { ActorName, useActorNames } from "../../../api/actor-names.tsx";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { shownMoment } from "../../../time/shown.ts";

export function HeldBack({
  hold: { held_at: since, held_by: by, reason },
}: {
  readonly hold: NonNullable<ResultsOfEntry["hold"]>;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const language = useLanguage();
  const names = useActorNames();
  return (
    <>
      <p>
        {words.heldSince(shownMoment(since, language))}{" "}
        <ActorName actor={by} names={names} />
      </p>
      {reason === undefined ? null : <p className="staff-written">{reason}</p>}
    </>
  );
}
