/**
 * Where a question, a passage, or a question set is used, and what a
 * correction of it reaches: a test keeps the version it was assembled with
 * until it is changed itself, and an examination until it is rescored
 * (`specs/platform/staff-interface/questions` "What a correction reaches").
 */
import type {
  ListedContent,
  ListedExamination,
  ReferringContent,
  Scope,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { usePages } from "../../api/lists.ts";
import { Row } from "../../components/index.ts";
import { Listing } from "../../lists/listing.tsx";
import { itemBankStrings } from "../../locales/part-strings.ts";
import { ActionLink, Link } from "../../navigation/routing.tsx";

/** The examinations of `test`, each a link that rescores it with `item`. */
function Rescorings({
  test,
  item,
}: {
  readonly test: ReferringContent;
  readonly item: string;
}): ReactNode {
  const { used: words } = itemBankStrings.useStrings();
  const pages = usePages<ListedExamination>(`/v1/examinations?test=${test.id}`);
  return (
    <Listing
      label={test.title}
      pages={pages}
      rowKey={({ id }) => id}
      emptyText={words.nowhere}
    >
      {({ id, title }) => (
        <Row
          title={
            <Link to={`/examinations/${id}/results/rescoring?item=${item}`}>
              {title}
            </Link>
          }
        >
          {test.title}
        </Row>
      )}
    </Listing>
  );
}

/** What holds `content`, each with the version it holds. */
export function WhereUsed({
  content,
  scopes,
}: {
  readonly content: ListedContent;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const { used: words, itemBank, questionSet } = itemBankStrings.useStrings();
  const pages = usePages<ReferringContent>(
    `/v1/content/${content.id}/references`,
  );
  const isWriter = scopes.includes("content:write");
  const isPassage = content.kind === "stimulus";
  const isSet = content.kind === "section";
  const isEarlier = ({ referenced_versions: versions }: ReferringContent) =>
    versions.some((version) => version < content.version);
  const rescored =
    content.kind === "item" &&
    scopes.includes("results:write") &&
    scopes.includes("examinations:read")
      ? (pages.rows ?? []).filter(
          (holder) => isEarlier(holder) && holder.examinations,
        )
      : [];
  // A question names its passage alone, and a test the version of both.
  const isCorrected = isPassage
    ? content.version > 1 && (pages.rows ?? []).length > 0
    : pages.rows?.some(isEarlier) === true;
  return (
    <section className="staff-section">
      <h2>{isPassage ? words.itsQuestions : words.heading}</h2>
      {isCorrected ? (
        <p>
          {isPassage
            ? words.reachedByPassage
            : isSet
              ? questionSet.reached
              : words.reached}
        </p>
      ) : null}
      <Listing
        label={isPassage ? words.itsQuestions : words.heading}
        pages={pages}
        rowKey={({ id }) => id}
        emptyText={isPassage ? words.noQuestion : words.nowhere}
      >
        {(holder) => (
          <Row
            title={<Link to={`/item-bank/${holder.id}`}>{holder.title}</Link>}
            actions={
              isWriter && isEarlier(holder) && holder.kind === "test" ? (
                <ActionLink
                  to={`/item-bank/${holder.id}/revision`}
                  variant="text"
                >
                  {words.changeTest}
                </ActionLink>
              ) : undefined
            }
          >
            {[
              isEarlier(holder)
                ? words.keeps(holder.referenced_versions.join(", "))
                : isPassage
                  ? undefined
                  : words.holds(content.version),
              holder.examinations
                ? words.examinations(holder.examinations)
                : undefined,
            ]
              .filter(Boolean)
              .join(" \u00b7 ")}
          </Row>
        )}
      </Listing>
      {rescored.length === 0 ? null : (
        <>
          <h3>{words.rescore}</h3>
          <p>{words.rescorePurpose}</p>
          {rescored.map((test) => (
            <Rescorings key={test.id} test={test} item={content.id} />
          ))}
        </>
      )}
      {isWriter && !isPassage ? (
        <div>
          <ActionLink
            to={`/item-bank/assembly?${isSet ? "question_set" : "item"}=${content.id}`}
          >
            {itemBank.putInNewTest}
          </ActionLink>
        </div>
      ) : null}
    </section>
  );
}
