/**
 * Rescoring an examination with what was corrected since: a question, or the
 * scoring of its test, each by one button, or with the reason why it cannot
 * be used. A question annulled in another examination is annulled here too on
 * its page.
 */
import type {
  CorrectedContent,
  RescoredExamination,
  Scope,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { usePages } from "../../../api/lists.ts";
import { useLoaded } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Button, Row } from "../../../components/index.ts";
import { Listing } from "../../../lists/listing.tsx";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { ActionLink, Link, useNavigate } from "../../../navigation/routing.tsx";
import { shownMoment } from "../../../time/shown.ts";
import { LackingResult } from "../../lacking-result.tsx";

/**
 * Whether `content` is a question that nothing but its points keeps from being
 * used without a version of the test that counts them.
 */
function goesWithTest({ kind, differences }: CorrectedContent): boolean {
  return (
    kind === "item" && differences.every(({ kind: what }) => what === "points")
  );
}

/**
 * What is corrected, when, and by whom, and, where a rescoring with it would
 * be refused, why.
 */
function CorrectedNote({
  content,
}: {
  readonly content: CorrectedContent;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const language = useLanguage();
  const list = new Intl.ListFormat(language);
  const { scoring, items = 0, differences, corrected_by: name } = content;
  const { marks_out_of_range: marks = 0, annulled_in: annulled } = content;
  const kind =
    scoring === undefined
      ? words.correctedQuestion
      : scoring.length === 0
        ? words.rescoredScoring
        : words.correctedScoring(
            list.format(scoring.map((part) => words.scoringParts[part])),
          );
  return (
    <>
      <p>
        {[
          kind,
          shownMoment(content.corrected_at, language),
          ...(name === undefined ? [] : [name]),
        ].join(" \u00b7 ")}
      </p>
      {annulled === undefined ? null : (
        <p>{words.annulledIn(annulled.title, annulled.reason)}</p>
      )}
      {items === 0 ? null : <p>{words.correctedWithIt(items)}</p>}
      {marks === 0 ? null : <p>{words.marksOutOfRange(marks)}</p>}
      {differences.length === 0 ? null : (
        <p>
          {goesWithTest(content)
            ? words.pointsChanged
            : words.cannotBeUsed(
                list.format(
                  differences.map(({ kind: what, place }) =>
                    words.differences[what](place),
                  ),
                ),
              )}
        </p>
      )}
    </>
  );
}

/**
 * The screen that rescores the examination `id`, for a staff member whose
 * scopes are `scopes`.
 */
export function Rescoring({
  id,
  scopes,
}: {
  readonly id: string;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const path = `/v1/examinations/${id}`;
  const examination = useLoaded<RescoredExamination>(path);
  const corrected = usePages<CorrectedContent>(`${path}/corrected-content`);
  const rescoring = useOperation();
  const navigate = useNavigate();
  const parent = {
    to: `/examinations/${id}/results`,
    title: examination.value?.title ?? words.title,
  };
  if (examination.value === undefined || corrected.rows === undefined) {
    return (
      <UnreadPage
        title={words.rescore}
        parent={parent}
        refusal={examination.refusal ?? corrected.refusal}
      />
    );
  }
  const rescore = async ({ kind, id: item, version }: CorrectedContent) => {
    const rescored = await rescoring.send<RescoredExamination>(
      "POST",
      `${path}/rescoring`,
      { body: kind === "test" ? { test_version: version } : { item, version } },
    );
    if (rescored === undefined) {
      corrected.reload();
    } else {
      navigate(parent.to);
    }
  };
  // The list offers what the kernel accepts, unless it changed since.
  const rules = {
    invalid_request: words.correctedMeanwhile,
    "/version": words.correctedMeanwhile,
    "/test_version": words.correctedMeanwhile,
  };
  const readsContent = scopes.includes("content:read");
  const toTest = (
    <ActionLink to={`/item-bank/${examination.value.test}`}>
      {words.openQuestions}
    </ActionLink>
  );
  return (
    <Page
      title={words.rescore}
      parent={parent}
      lead={
        <>
          <p>{words.rescoreConsequences}</p>
          {corrected.rows.some((content) => content.leaves_engine_score) ? (
            <p>{words.leavesEngineScore}</p>
          ) : null}
        </>
      }
    >
      <RefusalNotice refusal={rescoring.refusal} rules={rules} isOfRows />
      <LackingResult examination={id} refusal={rescoring.refusal} />
      <section className="staff-section">
        <h2>{words.correctedSince}</h2>
        <Listing
          label={words.correctedSince}
          pages={corrected}
          // A question may be both corrected and annulled in another.
          rowKey={({ id: key, annulled_in: annulled }) =>
            annulled === undefined ? key : `annulled ${key}`
          }
          emptyText={words.noCorrection}
        >
          {(content) => (
            <Row
              title={
                readsContent ? (
                  <Link
                    to={`/item-bank/${content.id}/versions/${String(content.version)}`}
                  >
                    {content.title}
                  </Link>
                ) : (
                  content.title
                )
              }
              actions={
                content.annulled_in !== undefined ? (
                  readsContent ? (
                    <ActionLink
                      to={`/item-bank/${content.id}`}
                      label={words.openQuestionOf(content.title)}
                    >
                      {words.openQuestion}
                    </ActionLink>
                  ) : undefined
                ) : content.differences.length === 0 ? (
                  <Button
                    label={words.rescoreWith(content.title)}
                    onPress={() => rescore(content)}
                  >
                    {words.rescore}
                  </Button>
                ) : goesWithTest(content) && readsContent ? (
                  toTest
                ) : undefined
              }
            >
              <CorrectedNote content={content} />
            </Row>
          )}
        </Listing>
        {corrected.rows.length === 0 && readsContent ? (
          <div className="staff-actions">{toTest}</div>
        ) : null}
      </section>
    </Page>
  );
}
