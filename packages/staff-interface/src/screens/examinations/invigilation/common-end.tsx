/**
 * When every attempt of an examination ends, whatever time its candidates
 * have left or are given, beside the controls that pause them and that give
 * time.
 */
import type { ExaminationInFull } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Link } from "../../../navigation/routing.tsx";
import { shownAt } from "../../../time/shown.ts";
import { changesWhole, type Reach } from "../reach.ts";

/**
 * The end of `examination`, if it states one, with whose time it cuts short,
 * and the way to change it for who may.
 */
export function CommonEnd({
  examination,
  cuts,
  me,
}: {
  readonly examination: Pick<
    ExaminationInFull,
    "covers_every_entry" | "ends_at" | "id"
  >;
  /** Whose time it cuts short: a candidate's name, or of how many. */
  readonly cuts: string | number;
  readonly me: Reach;
}): ReactNode {
  const words = examinationsStrings.useStrings().invigilation;
  const language = useLanguage();
  const { id, ends_at: end } = examination;
  if (end === undefined) {
    return null;
  }
  return (
    <p>
      {words.commonEnd(shownAt(end, language))}
      {cuts === 0 ? null : ` ${words.endCuts(cuts)}`}
      {changesWhole(me, examination) ? (
        <>
          {" "}
          <Link to={`/examinations/${id}/settings`}>{words.changeEnd}</Link>
        </>
      ) : null}
    </p>
  );
}
