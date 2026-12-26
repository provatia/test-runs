/** What a question set holds, and how much of it each candidate is given. */
import type { QuestionSetVersion } from "@provatia/platform-client";
import { type ReactNode, useMemo } from "react";

import { usePagedRows } from "../../api/lists.ts";
import { Row } from "../../components/index.ts";
import { Listing } from "../../lists/listing.tsx";
import { QuestionNote } from "../../lists/question-note.tsx";
import { useStrings } from "../../locales/localization.tsx";
import { itemBankStrings } from "../../locales/part-strings.ts";
import { Link } from "../../navigation/routing.tsx";
import { useListed } from "./listed.ts";
import { nameOf } from "./question/words.ts";

/** The question set `stored`. */
export function QuestionSetShown({
  stored: { id, question_set: set },
}: {
  readonly stored: QuestionSetVersion;
}): ReactNode {
  const { content } = useStrings();
  const { assembly, questionSet: words } = itemBankStrings.useStrings();
  const {
    value: contents,
    refusal,
    reload,
  } = useListed(set.items.map(({ item }) => item));
  const { select, shuffle, instructions } = set;
  const held = set.items.length;
  const rows = useMemo(
    () =>
      contents &&
      set.items.map(({ item, version }, index) => ({
        key: String(index),
        id: item,
        version,
        listed: contents.get(item),
      })),
    [set, contents],
  );
  const pages = usePagedRows(id, rows, { refusal, reload });
  return (
    <section className="staff-section">
      <h2>{words.itsQuestions}</h2>
      <p>
        {select === undefined
          ? shuffle
            ? words.allShuffled
            : words.all
          : shuffle
            ? words.someShuffled(select, held)
            : words.some(select, held)}
      </p>
      {instructions === undefined ? null : (
        <dl className="staff-facts">
          <dt>{assembly.instructions}</dt>
          <dd>{nameOf(instructions)}</dd>
        </dl>
      )}
      <Listing
        label={words.itsQuestions}
        pages={pages}
        rowKey={({ key }) => key}
        emptyText=""
      >
        {({ id: item, version, listed }) => (
          <Row
            title={
              <Link to={`/item-bank/${item}`}>{listed?.title ?? item}</Link>
            }
          >
            {listed === undefined ? undefined : (
              <QuestionNote question={listed}>
                {version === undefined || version === listed.version
                  ? undefined
                  : content.versionNumber(version)}
              </QuestionNote>
            )}
          </Row>
        )}
      </Listing>
    </section>
  );
}
