/**
 * What was corrected since an examination, or annulled in another one, and is
 * not in force in it, as the confirmation of its release says first
 * (`specs/platform/staff-interface/results` "Corrections are said before the
 * release"), and its page once candidates read results without one
 * (`specs/platform/staff-interface/examinations` "Corrections after the
 * results").
 */
import type { CorrectedContent, NotTakenOver } from "@provatia/platform-client";
import type { ReactNode } from "react";

import type { ListPage } from "../../../api/lists.ts";
import { useLoaded } from "../../../api/loading.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Notice } from "../../../components/index.ts";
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
  isReleased = false,
}: {
  /** The identifier of the examination. */
  readonly examination: string;
  readonly contents: readonly NotTakenOver[] | undefined;
  readonly rescores: boolean;
  /** Whether candidates read the results already. */
  readonly isReleased?: boolean;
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
            {isReleased ? words.useCorrection : words.lookAtCorrected}
          </ActionLink>
        </p>
      ) : null}
    </>
  );
}

/**
 * What the page of the examination `id`, whose results candidates read without
 * a release of staff, says to who may rescore it.
 */
export function CorrectedSince({ id }: { readonly id: string }): ReactNode {
  const { value, refusal } = useLoaded<ListPage<CorrectedContent>>(
    `/v1/examinations/${id}/corrected-content?limit=100`,
    { isAside: true },
  );
  const contents = value?.data.map((content) => ({
    ...content,
    annulled: content.annulled_in !== undefined,
  }));
  return contents === undefined || contents.length === 0 ? (
    <RefusalNotice refusal={refusal} />
  ) : (
    <Notice>
      <CorrectionsNotTakenOver
        examination={id}
        contents={contents}
        rescores
        isReleased
      />
    </Notice>
  );
}
