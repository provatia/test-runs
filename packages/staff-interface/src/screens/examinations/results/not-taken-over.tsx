/**
 * What was corrected since an examination, or annulled in another one, and is
 * not in force in it, as the confirmation of its release says first
 * (`specs/platform/staff-interface/results` "Corrections are said before the
 * release").
 */
import type { NotTakenOver } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { ActionLink } from "../../../navigation/routing.tsx";

/** How many questions are named at most. */
const NAMED = 3;

/** The titles of the first of `contents`, or how many they are without them. */
function Titles({
  contents,
}: {
  readonly contents: readonly NotTakenOver[];
}): ReactNode {
  const language = useLanguage();
  const titles = contents.flatMap(({ title }) => title ?? []);
  return titles.length === 0 ? (
    contents.length.toLocaleString(language)
  ) : (
    // The questions may be of any language.
    <span lang="">
      {[
        ...titles.slice(0, NAMED),
        ...(titles.length > NAMED ? ["…"] : []),
      ].join("; ")}
    </span>
  );
}

/**
 * Says what `contents` are, `undefined` where that could not be checked, and
 * leads whoever `rescores` to the page that takes them over.
 */
export function CorrectionsNotTakenOver({
  examination,
  contents,
  rescores,
}: {
  /** The identifier of the examination. */
  readonly examination: string;
  readonly contents: readonly NotTakenOver[] | undefined;
  readonly rescores: boolean;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  if (contents === undefined) {
    return <p>{words.correctedUnchecked}</p>;
  }
  const annulled = contents.filter((content) => content.annulled);
  const corrected = contents.filter((content) => !content.annulled);
  return contents.length === 0 ? null : (
    <>
      {annulled.length === 0 ? null : (
        <p>
          {words.annulledElsewhere}: <Titles contents={annulled} />
        </p>
      )}
      {corrected.length === 0 ? null : (
        <p>
          {words.correctedNotUsed}: <Titles contents={corrected} />
        </p>
      )}
      {rescores ? (
        <p>
          <ActionLink to={`/examinations/${examination}/results/rescoring`}>
            {words.lookAtCorrected}
          </ActionLink>
        </p>
      ) : null}
    </>
  );
}
