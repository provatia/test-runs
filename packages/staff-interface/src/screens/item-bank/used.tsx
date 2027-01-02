/**
 * Where a question, a passage, or a question set is used, and what a
 * correction of it reaches: an examination keeps the version it was published
 * with until it is given another, a test the version it was assembled with
 * until it is changed itself, and what a test holds through a question set
 * waits for the set (`specs/platform/staff-interface/questions` "What a
 * correction reaches" and "Change of what holds a question"). A changed test
 * names the examinations that go on with an earlier version of it
 * (`specs/platform/staff-interface/tests` "Examinations that keep an earlier
 * version of a test").
 */
import type {
  Content,
  ExaminationOfContent,
  ReferringContent,
  Scope,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { usePages } from "../../api/lists.ts";
import { useOperation } from "../../api/operation.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import { Row } from "../../components/index.ts";
import { Listing } from "../../lists/listing.tsx";
import type { Language } from "../../locales/locale.ts";
import { useLanguage } from "../../locales/localization.tsx";
import {
  type ItemBankStrings,
  itemBankStrings,
} from "../../locales/part-strings.ts";
import { ActionLink, Link } from "../../navigation/routing.tsx";
import { currentTime } from "../../time/current.ts";
import { shownMoment } from "../../time/shown.ts";
import { AnnulmentButton } from "./annulment.tsx";

/** Whether one of `versions` is earlier than the latest of `content`. */
function isEarlier(versions: readonly number[], content: Content): boolean {
  return versions.some((version) => version < content.version);
}

/** The texts that say something, each a sentence. */
function sentences(texts: readonly (string | undefined)[]): string {
  return texts
    .filter((text) => text !== undefined)
    .map((text) => `${text}.`)
    .join(" ");
}

/** What decides whether to rescore an examination, and how soon. */
function standing(
  { state, opens_at: opens, started, released }: ExaminationOfContent,
  words: ItemBankStrings["used"],
  language: Language,
): readonly string[] {
  if (state === "published" && Date.parse(opens) > currentTime()) {
    return [words.opens(shownMoment(opens, language))];
  }
  return [
    ...(state === "published" ? [words.unclosed] : []),
    ...(released > 0
      ? [words.released]
      : state === "closed"
        ? [words.unreleased]
        : []),
    words.started(started),
  ];
}

/**
 * The examinations that hold the question or the passage `content`, each with
 * the version that scores it, or that whoever begins next reads, and, where
 * that is an earlier one, the way to giving it the latest. Nobody begins a
 * closed one, which keeps its passage.
 */
function Examinations({
  content,
  scopes,
}: {
  readonly content: Content;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const { used: words } = itemBankStrings.useStrings();
  const language = useLanguage();
  const pages = usePages<ExaminationOfContent>(
    `/v1/content/${content.id}/examinations`,
  );
  const reading = useOperation({ isOfRows: true });
  const mayRescore = scopes.includes("results:write");
  const isShown = scopes.includes("examinations:read");
  const rows = pages.rows ?? [];
  const isPassage = content.kind === "stimulus";
  const waits = ({ versions, state }: ExaminationOfContent) =>
    isEarlier(versions, content) && !(isPassage && state === "closed");
  const isCorrected = rows.some(waits);
  const givesPoints = ({ started, annulled }: ExaminationOfContent) =>
    mayRescore && !isPassage && started > 0 && !annulled;
  if (pages.rows?.length === 0 && !pages.hasOthers) {
    return null;
  }
  const heading = isPassage
    ? isCorrected
      ? words.usePassage
      : words.examinationsOfPassage
    : isCorrected
      ? words.useCorrected
      : words.examinationsOf;
  return (
    <section className="staff-section">
      <h2>{heading}</h2>
      {isCorrected ? (
        <p>
          {[
            isPassage
              ? words.reachesWhoBegins(content.version)
              : words.reachesExaminations(content.version),
            ...(mayRescore ? [] : [words.byAdministrator]),
            ...(rows.some(givesPoints) ? [words.withoutRightAnswer] : []),
          ].join(" ")}
        </p>
      ) : null}
      <RefusalNotice refusal={reading.refusal} isOfRows />
      <Listing
        label={heading}
        pages={pages}
        rowKey={({ id }) => id}
        // The deliveries of previews may fill a page.
        emptyText={words.noneOnPage}
      >
        {(examination) => {
          const { id, title, versions, started, annulled } = examination;
          const isLatest = !waits(examination);
          const correction =
            isPassage || started === 0
              ? words.useVersion(content.version)
              : words.rescore;
          return (
            <Row
              title={
                isShown ? (
                  <Link to={`/examinations/${id}`}>{title}</Link>
                ) : (
                  title
                )
              }
              actions={
                mayRescore ? (
                  <>
                    {givesPoints(examination) ? (
                      <AnnulmentButton
                        question={content.id}
                        examination={examination}
                        isLatest={isLatest}
                        reading={reading}
                        onAnnulled={pages.reload}
                      />
                    ) : null}
                    {isLatest ? null : (
                      <ActionLink
                        to={`/examinations/${id}/results/rescoring`}
                        label={words.of(correction, title)}
                      >
                        {correction}
                      </ActionLink>
                    )}
                  </>
                ) : undefined
              }
            >
              {sentences([
                words.holds(versions.join(", ")),
                ...standing(examination, words, language),
                annulled ? words.annulled : undefined,
              ])}
            </Row>
          );
        }}
      </Listing>
    </section>
  );
}

/** The published examinations that go on with an earlier version of `test`. */
export function KeptEarlier({
  test,
  scopes,
}: {
  readonly test: Content;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const { used: words } = itemBankStrings.useStrings();
  const language = useLanguage();
  const pages = usePages<ExaminationOfContent>(
    test.version === 1 ? undefined : `/v1/content/${test.id}/examinations`,
  );
  const rows = pages.rows?.filter(
    ({ state, versions }) => state === "published" && isEarlier(versions, test),
  );
  if (rows === undefined || (rows.length === 0 && !pages.hasOthers)) {
    return null;
  }
  const isShown = scopes.includes("examinations:read");
  return (
    <section className="staff-section">
      <h2>{words.keptEarlier}</h2>
      <p>{words.keptAsPublished}</p>
      <Listing
        label={words.keptEarlier}
        pages={{ ...pages, rows }}
        rowKey={({ id }) => id}
        emptyText={words.noneOnPage}
      >
        {(examination) => {
          const { id, title, versions } = examination;
          return (
            <Row
              title={
                isShown ? (
                  <Link to={`/examinations/${id}`}>{title}</Link>
                ) : (
                  title
                )
              }
              actions={
                scopes.includes("examinations:write") ? (
                  <ActionLink
                    to={`/examinations/new?like=${id}`}
                    variant="text"
                    label={words.of(words.makeLike, title)}
                  >
                    {words.makeLike}
                  </ActionLink>
                ) : undefined
              }
            >
              {sentences([
                words.keeps(versions.join(", ")),
                ...standing(examination, words, language),
              ])}
            </Row>
          );
        }}
      </Listing>
    </section>
  );
}

/** What holds `content`, each with the version it holds. */
export function WhereUsed({
  content,
  scopes,
}: {
  readonly content: Content;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const { used: words, itemBank } = itemBankStrings.useStrings();
  const list = new Intl.ListFormat(useLanguage());
  const pages = usePages<ReferringContent>(
    `/v1/content/${content.id}/references`,
  );
  const isQuestion = content.kind === "item";
  const isPassage = content.kind === "stimulus";
  const isSet = content.kind === "section";
  /** The sets through which `holder` holds an earlier version. */
  const waitsFor = ({ through = [] }: ReferringContent) =>
    through.filter((set) => isEarlier(set.referenced_versions, content));
  const isKept = ({ referenced_versions: versions }: ReferringContent) =>
    isEarlier(versions, content);
  // A question names its passage alone, and a test the version of both.
  const isCorrected = isPassage
    ? content.version > 1 && (pages.rows ?? []).length > 0
    : pages.rows?.some(isKept) === true;
  const heading = isPassage
    ? words.itsQuestions
    : isQuestion && isCorrected
      ? words.forTheNext
      : words.heading;
  return (
    <>
      {isQuestion || isPassage ? (
        <Examinations content={content} scopes={scopes} />
      ) : null}
      <section className="staff-section">
        <h2>{heading}</h2>
        {isCorrected ? (
          <p>{isPassage ? words.reachedByPassage : words.reached}</p>
        ) : null}
        <Listing
          label={heading}
          pages={pages}
          rowKey={({ id }) => id}
          emptyText={isPassage ? words.noQuestion : words.nowhere}
        >
          {(holder) => {
            const sets = waitsFor(holder);
            const change =
              holder.kind === "test" ? words.changeTest : words.changeSet;
            return (
              <Row
                title={
                  <Link to={`/item-bank/${holder.id}`}>{holder.title}</Link>
                }
                actions={
                  isKept(holder) &&
                  holder.kind !== "item" &&
                  sets.length === 0 ? (
                    <ActionLink
                      to={`/item-bank/${holder.id}/revision`}
                      variant="text"
                      label={words.of(change, holder.title)}
                    >
                      {change}
                    </ActionLink>
                  ) : undefined
                }
              >
                {sentences([
                  isPassage ? undefined : itemBank.kinds[holder.kind],
                  isKept(holder)
                    ? words.keeps(holder.referenced_versions.join(", "))
                    : isPassage
                      ? undefined
                      : words.holds(String(content.version)),
                  sets.length === 0
                    ? undefined
                    : words.setFirst(
                        list.format(sets.map(({ title }) => title)),
                      ),
                  holder.examinations && !isQuestion
                    ? words.examinations(holder.examinations)
                    : undefined,
                ])}
              </Row>
            );
          }}
        </Listing>
        {isPassage ? null : (
          <div>
            <ActionLink
              to={`/item-bank/assembly?${isSet ? "question_set" : "item"}=${content.id}`}
            >
              {itemBank.putInNewTest(1)}
            </ActionLink>
          </div>
        )}
      </section>
    </>
  );
}
