/**
 * What was corrected since an examination, or annulled in another one, and is
 * not in force in it, as the confirmation of its release says first
 * (`specs/platform/staff-interface/results` "Corrections are said before the
 * release"), and its page while it is open and once candidates read results
 * without one (`specs/platform/staff-interface/examinations` "Corrections
 * after the publication").
 */
import type {
  CorrectedContent,
  NotTakenOver,
  Scope,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import type { ListPage } from "../../../api/lists.ts";
import { useLoaded } from "../../../api/loading.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Notice } from "../../../components/index.ts";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { ActionLink } from "../../../navigation/routing.tsx";

/** How many of a kind are named at most. */
const NAMED = 3;

/** What holds of what is called `titles`, with the first of them. */
function Named({
  text,
  titles,
}: {
  readonly text: string;
  readonly titles: readonly string[];
}): ReactNode {
  return (
    <p>
      {text}: {/* The titles may be of any language. */}
      <span lang="">
        {[
          ...titles.slice(0, NAMED),
          ...(titles.length > NAMED ? ["…"] : []),
        ].join("; ")}
      </span>
    </p>
  );
}

/**
 * Says what `contents` are, `undefined` where that could not be checked, and
 * leads whoever `rescores` to the page that takes them over.
 */
export function CorrectionsNotTakenOver({
  examination,
  contents,
  hasOtherFiles = false,
  rescores,
  isReleased = false,
}: {
  /** The identifier of the examination. */
  readonly examination: string;
  readonly contents: readonly NotTakenOver[] | undefined;
  /** Whether the test shows another file in its instructions since. */
  readonly hasOtherFiles?: boolean;
  readonly rescores: boolean;
  /** Whether candidates read the results already. */
  readonly isReleased?: boolean;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  if (contents === undefined) {
    return <p>{words.correctedUnchecked}</p>;
  }
  if (contents.length === 0 && !hasOtherFiles) {
    return null;
  }
  const questions = contents.filter(({ kind }) => kind === "item");
  const later = questions.filter(({ annulled }) => !annulled);
  const corrected = later.filter(({ restored }) => !restored);
  const putBack = later.filter(({ restored }) => restored);
  const titlesOf = (those: readonly NotTakenOver[]) =>
    those.flatMap(({ title }) => title ?? []);
  const annulledTitles = titlesOf(questions.filter(({ annulled }) => annulled));
  const correctedTitles = titlesOf(corrected);
  const replacedTitles = titlesOf(
    putBack.filter(({ was_replaced: wasReplaced }) => wasReplaced),
  );
  const putBackTitles = titlesOf(
    putBack.filter(({ was_replaced: wasReplaced }) => !wasReplaced),
  );
  const tests = contents.filter(({ kind }) => kind === "test");
  const passageTitles = titlesOf(
    contents.filter(({ kind }) => kind === "stimulus"),
  );
  return (
    <>
      {annulledTitles.length === 0 ? null : (
        <Named text={words.annulledElsewhere} titles={annulledTitles} />
      )}
      {corrected.length === 0 ? null : correctedTitles.length === 0 ? (
        // Whoever reads no content is not told the title of a later version.
        <p>{words.questionsCorrected(corrected.length)}</p>
      ) : (
        <Named text={words.correctedNotUsed} titles={correctedTitles} />
      )}
      {putBackTitles.length === 0 ? null : (
        <Named text={words.putBackNotUsed} titles={putBackTitles} />
      )}
      {replacedTitles.length === 0 ? null : (
        <Named text={words.putBackToReplaced} titles={replacedTitles} />
      )}
      {putBack.some(({ title }) => title === undefined) ? (
        <p>{words.questionsPutBack(putBack.length)}</p>
      ) : null}
      {tests.map(({ id, restored }) => (
        <p key={id}>
          {restored ? words.scoringPutBack : words.scoringCorrected}
        </p>
      ))}
      {passageTitles.length === 0 ? null : (
        <Named text={words.passagesNotUsed} titles={passageTitles} />
      )}
      {hasOtherFiles ? <p>{words.filesNotUsed}</p> : null}
      <p>
        {rescores ? (
          <ActionLink to={`/examinations/${examination}/results/rescoring`}>
            {isReleased ? words.useCorrection : words.lookAtCorrected}
          </ActionLink>
        ) : (
          words.askAboutCorrected
        )}
      </p>
    </>
  );
}

/**
 * What the page of the examination `id`, which is open or whose results
 * candidates read without a release of staff, says to who may rescore it and
 * whose scopes are `scopes`: what a rescoring takes over, and the question sets
 * that none does.
 */
export function CorrectedSince({
  id,
  scopes,
}: {
  readonly id: string;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const { results: words, examinations } = examinationsStrings.useStrings();
  const { value, refusal } = useLoaded<ListPage<CorrectedContent>>(
    `/v1/examinations/${id}/corrected-content?limit=100`,
    { isAside: true },
  );
  const all = value?.data ?? [];
  const sets = all.filter(({ kind }) => kind === "section");
  const contents = all.flatMap((content): readonly NotTakenOver[] => {
    const { id: changed, kind, title, scoring, passages = [] } = content;
    const annulled = content.annulled_in !== undefined;
    const restored = content.restored_version !== undefined;
    const wasReplaced = content.taken_back !== undefined;
    return [
      ...(kind === "section" ||
      (kind === "test" && scoring === undefined) ||
      // Its title alone is another.
      content.changes?.length === 0 ||
      // Everyone has its points, which it would take back.
      content.annulled_here === true
        ? []
        : [
            {
              id: changed,
              kind,
              title,
              annulled,
              restored,
              was_replaced: wasReplaced,
            },
          ]),
      ...passages.map((passage) => ({
        id: changed,
        kind: "stimulus" as const,
        title: passage,
        annulled: false,
        restored: false,
        was_replaced: false,
      })),
    ];
  });
  const hasOtherFiles = all.some(({ other_files: has }) => has === true);
  return contents.length === 0 && sets.length === 0 && !hasOtherFiles ? (
    <RefusalNotice refusal={refusal} />
  ) : (
    <Notice>
      <CorrectionsNotTakenOver
        examination={id}
        contents={contents}
        hasOtherFiles={hasOtherFiles}
        rescores
        isReleased
      />
      {sets.length === 0 ? null : (
        <>
          <Named
            text={words.setsNotUsed}
            titles={sets.map(({ title }) => title)}
          />
          {scopes.includes("examinations:write") ? (
            <p>
              <ActionLink to={`/examinations/new?like=${id}`}>
                {examinations.makeLike}
              </ActionLink>
            </p>
          ) : null}
        </>
      )}
    </Notice>
  );
}
