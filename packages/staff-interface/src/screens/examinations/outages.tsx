/**
 * What the pages of an examination say of the times in which the kernel did not
 * serve (`specs/platform/outages` "Outage told to staff").
 */
import type { Examination } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { Notice } from "../../components/index.ts";
import { useLanguage } from "../../locales/localization.tsx";
import { examinationsStrings } from "../../locales/part-strings.ts";
import { shownWindow } from "../../time/shown.ts";

/** The notice of the outages of `examination`: nothing when there was none. */
export function OutagesNotice({
  examination,
}: {
  readonly examination: Pick<Examination, "outages">;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const language = useLanguage();
  const { outages = [] } = examination;
  return outages.length === 0 ? null : (
    <Notice>
      {outages.map(({ began_at: began, ended_at: ended }) => (
        <p key={ended}>{words.wasAway(shownWindow(began, ended, language))}</p>
      ))}
      <p>{words.timeStoodStill}</p>
    </Notice>
  );
}
