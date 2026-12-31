/** What keeps a content object from being deleted. */
import type {
  ListedExamination,
  ReferencedBy,
  Scope,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { usePages } from "../../api/lists.ts";
import { Row } from "../../components/index.ts";
import { Listing } from "../../lists/listing.tsx";
import { useStrings } from "../../locales/localization.tsx";
import { itemBankStrings } from "../../locales/part-strings.ts";
import { Link } from "../../navigation/routing.tsx";

/** The examinations that offer the test `test`, each a link to it. */
function Offering({ test }: { readonly test: string }): ReactNode {
  const { itemBank: words } = itemBankStrings.useStrings();
  const pages = usePages<ListedExamination>(`/v1/examinations?test=${test}`);
  return (
    <Listing
      label={words.usedByExaminations}
      pages={pages}
      rowKey={({ id }) => id}
      emptyText={words.usedByNoneNow}
    >
      {({ id, title }) => (
        <Row title={<Link to={`/examinations/${id}`}>{title}</Link>} />
      )}
    </Listing>
  );
}

/** What `referencedBy` states, which keeps `content` from being deleted. */
export function References({
  content,
  referencedBy,
  scopes,
}: {
  /** The content's identifier. */
  readonly content: string;
  readonly referencedBy: ReferencedBy;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const strings = useStrings();
  const { itemBank: words } = itemBankStrings.useStrings();
  const {
    examinations,
    test_versions: tests,
    content: referring,
    deliveries,
  } = referencedBy;
  return (
    <dl className="staff-facts">
      {examinations === 0 ? null : (
        <>
          <dt>{words.usedByExaminations}</dt>
          <dd>
            {scopes.includes("examinations:read") ? (
              <Offering test={content} />
            ) : (
              examinations
            )}
          </dd>
        </>
      )}
      {tests.length === 0 ? null : (
        <>
          <dt>{words.usedByTests}</dt>
          <dd>
            <ul className="staff-list">
              {tests.map(({ test, title, version }) => (
                <li key={`${test} ${String(version)}`}>
                  <Link to={`/item-bank/${test}/versions/${String(version)}`}>
                    {title} {strings.content.versionNumber(version)}
                  </Link>
                </li>
              ))}
            </ul>
          </dd>
        </>
      )}
      {referring.length === 0 ? null : (
        <>
          <dt>{words.usedByQuestions}</dt>
          <dd>
            <ul className="staff-list">
              {referring.map(({ content: id, title }) => (
                <li key={id}>
                  <Link to={`/item-bank/${id}`}>{title}</Link>
                </li>
              ))}
            </ul>
          </dd>
        </>
      )}
      {deliveries.length === 0 ? null : (
        <>
          <dt>{words.usedByDeliveries}</dt>
          <dd>{deliveries.join(", ")}</dd>
        </>
      )}
    </dl>
  );
}
