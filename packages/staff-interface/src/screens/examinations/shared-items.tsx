/**
 * The other examinations that can show questions of a draft, which its page
 * and the confirmation of its publication name
 * (`specs/platform/staff-interface/examinations` "Shared items before the
 * publication").
 */
import type { ExaminationInFull } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { Notice } from "../../components/index.ts";
import { examinationsStrings } from "../../locales/part-strings.ts";

/** How many examinations the platform names, where more share questions. */
const NAMED = 20;

/** The examinations that share questions with a draft. */
export type Shared = NonNullable<ExaminationInFull["shared_items"]>;

/** The first `titles` of `count` questions, after what they are. */
function Titles({
  titles,
  count,
}: {
  readonly titles: readonly string[];
  readonly count: number;
}): ReactNode {
  return (
    <>
      {": "}
      {/* The questions may be of any language. */}
      <span lang="">{titles.join("; ")}</span>
      {titles.length < count ? "; …" : null}
    </>
  );
}

/** The examinations `shared`, each with what of the draft it can show. */
export function SharedItems({
  shared,
}: {
  readonly shared: Shared;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const isFaulty = shared.some(({ annulled = 0 }) => annulled > 0);
  return (
    <div className="staff-said-of-list">
      <p>{words.sharedConsequences}</p>
      {isFaulty ? <p>{words.annulledConsequences}</p> : null}
      <ul className="staff-list" aria-label={words.sharedItems}>
        {shared.map((other) => (
          <li key={other.examination}>
            {other.same_test
              ? words.sameTestAs(other.title)
              : words.sharedWith(other.title, other.items)}
            {other.same_test || other.titles === undefined ? null : (
              <Titles titles={other.titles} count={other.items} />
            )}
            {(other.annulled ?? 0) === 0 ? null : (
              <>
                {". "}
                {words.annulledThere(other.annulled ?? 0)}
                {other.annulled_titles === undefined ? null : (
                  <Titles
                    titles={other.annulled_titles}
                    count={other.annulled_titles.length}
                  />
                )}
              </>
            )}
          </li>
        ))}
      </ul>
      {shared.length < NAMED ? null : <p>{words.sharedLatest(NAMED)}</p>}
    </div>
  );
}

/**
 * What the page of the draft `examination` says of the questions it
 * shares: nothing when it shares none, and that it could not be checked
 * when the platform did not answer with them.
 */
export function SharedNotice({
  examination,
}: {
  readonly examination: ExaminationInFull;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const { shared_items: shared } = examination;
  if (shared === undefined) {
    return <Notice>{words.sharedUnchecked}</Notice>;
  }
  return shared.length === 0 ? null : (
    <Notice>
      <SharedItems shared={shared} />
    </Notice>
  );
}
