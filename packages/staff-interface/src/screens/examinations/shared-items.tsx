/**
 * The other examinations that can show questions of a draft that it does not
 * share on purpose, each with how many, which its page and the confirmation of
 * its publication name (`specs/platform/staff-interface/examinations` "Shared
 * items before the publication").
 */
import type { ExaminationInFull } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { Notice } from "../../components/index.ts";
import { examinationsStrings } from "../../locales/part-strings.ts";

/** The examinations that share questions with a draft. */
export type Shared = NonNullable<ExaminationInFull["shared_items"]>;

/** What candidates of the examinations `shared` have in common. */
export function SharedItems({
  shared,
}: {
  readonly shared: Shared;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  return (
    <div className="staff-said-of-list">
      <p>{words.sharedConsequences}</p>
      <ul className="staff-list" aria-label={words.sharedItems}>
        {shared.map(({ examination, title, items, qti_identifiers: names }) => (
          <li key={examination}>
            {words.sharedWith(title, items)}
            {/* What "Questions shared on purpose" of the settings takes. */}
            {names === undefined ? null : (
              <>
                {": "}
                <code>{names.join(" ")}</code>
              </>
            )}
          </li>
        ))}
      </ul>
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
