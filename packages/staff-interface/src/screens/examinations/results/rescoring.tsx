/**
 * Rescoring an examination with what was corrected since: a question, the
 * scoring of its test, or a passage, each with what of it changed and by one
 * button, which asks why, or with the reason why it cannot be used. A question
 * annulled in another examination, or whose earlier wording had no right
 * answer, is annulled here on its page.
 */
import type {
  CorrectedContent,
  CorrectedItem,
  ExaminationInFull,
  RescoredExamination,
  Scope,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { type ListPage, readEvery, usePages } from "../../../api/lists.ts";
import { useLoaded } from "../../../api/loading.ts";
import { isStill, useOperation } from "../../../api/operation.ts";
import {
  detailsAt,
  errorAt,
  OfRows,
  RefusalNotice,
} from "../../../api/refusal.tsx";
import {
  Button,
  Modal,
  Notice,
  Row,
  TextField,
} from "../../../components/index.ts";
import { Form } from "../../../forms/form.tsx";
import { Listing } from "../../../lists/listing.tsx";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { ActionLink, Link, useNavigate } from "../../../navigation/routing.tsx";
import { shownMoment } from "../../../time/shown.ts";
import { LackingResult } from "../../lacking-result.tsx";
import { storeCorrected } from "../next-version.ts";
import { PASS } from "../outcomes.ts";
import { rangeText } from "./marks.tsx";
import { useCause } from "./rescoring-changes.tsx";
import { useScoresAtWork, useWorkOnScores } from "./scores-at-work.tsx";

/** The lines the reason starts with. */
const REASON_LINES = 2;

/**
 * Whether `content` is a question that nothing but its points, or a passage
 * that the test does not hold, keeps from being used without a version of the
 * test that has both.
 */
function goesWithTest({ kind, differences }: CorrectedContent): boolean {
  return (
    kind === "item" &&
    differences.every(({ kind: what }) => ["points", "passage"].includes(what))
  );
}

/**
 * Whether `content` is a passage that only a next version of the test, which
 * holds it, is needed to present.
 */
function isWaitingPassage({ kind, differences }: CorrectedContent): boolean {
  return (
    kind === "stimulus" &&
    differences.every(({ kind: what }) => what === "passage")
  );
}

/**
 * Whether `content` is a question that whoever has started answered as it read
 * before, or without an option that it gives points for, and that does not
 * give everyone its points already.
 */
function isReworded({
  kind,
  changes,
  differences,
  annulled_here: isAnnulled,
}: CorrectedContent): boolean {
  return (
    kind === "item" &&
    isAnnulled !== true &&
    (changes?.includes("text") === true ||
      differences.some(({ kind: what }) => what === "choice_missing"))
  );
}

/** `titles`, each in quotation marks, as a list of `language`. */
function quoted(titles: readonly string[], language: string): string {
  return new Intl.ListFormat(language).format(
    titles.map((title) => `\u201c${title}\u201d`),
  );
}

/**
 * Which earlier version `content` is again, who had it replaced here, and what
 * of it changed.
 */
function Changed({
  content: { changes, restored_version: restored, taken_back: takenBack },
}: {
  readonly content: CorrectedContent;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const language = useLanguage();
  const list = new Intl.ListFormat(language);
  const { asked_at: time, asked_by: name, reason } = takenBack ?? {};
  return (
    <>
      {restored !== undefined ? (
        <p>
          {takenBack === undefined
            ? words.isAgain(restored)
            : words.isReplacedAgain(restored)}
        </p>
      ) : takenBack === undefined ? null : (
        <p>{words.wasReplaced}</p>
      )}
      {time === undefined || reason === undefined ? null : (
        <p>{words.replacedFor(reason, shownMoment(time, language), name)}</p>
      )}
      {changes === undefined ? null : (
        <p>
          {changes.length === 0
            ? words.nothingChanged
            : words.partsChanged(
                list.format(changes.map((part) => words.contentParts[part])),
              )}
        </p>
      )}
    </>
  );
}

/** What a rescoring with `content` brings beside it, and what it takes back. */
function Brought({
  content: {
    items = [],
    passages = [],
    other_files: hasOtherFiles,
    annulled_here: isAnnulled,
    differences,
  },
}: {
  readonly content: CorrectedContent;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const language = useLanguage();
  const isPutBack = ({
    restored_version: restored,
    was_replaced: wasReplaced,
  }: CorrectedItem) => restored !== undefined || wasReplaced;
  const corrected = items.filter(
    (item) => !isPutBack(item) && item.changes?.length !== 0,
  );
  const putBack = items.filter(isPutBack).map(({ title }) => title);
  return (
    <>
      {isAnnulled === true ? (
        <p>{differences.length === 0 ? words.takesPoints : words.annulled}</p>
      ) : null}
      {corrected.length === 0 ? null : (
        <p>{words.correctedWithIt(corrected.length)}</p>
      )}
      {putBack.length === 0 ? null : (
        <p>{words.putsBack(quoted(putBack, language))}</p>
      )}
      {passages.length === 0 ? null : (
        <p>{words.correctedPassages(quoted(passages, language))}</p>
      )}
      {hasOtherFiles === true ? <p>{words.otherFiles}</p> : null}
    </>
  );
}

/** Whether `difference` is that the test no longer says who passed. */
function lacksPassMark({
  kind,
  place,
}: NonNullable<CorrectedContent["differences"]>[number]): boolean {
  return kind === "outcome_missing" && place === PASS;
}

/** That the answers that have `marks` would have to be marked again, and why. */
function MarkedAgain({
  marks: { item, outcome, responses, given, gives },
  isOfTest,
  isOneOfSeveral,
}: {
  readonly marks: NonNullable<
    CorrectedContent["marks_in_other_ranges"]
  >[number];
  /** Whether what is corrected is the test, whose question is then named. */
  readonly isOfTest: boolean;
  /** Whether the question has other marks of which the same is said. */
  readonly isOneOfSeveral: boolean;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const language = useLanguage();
  const said = words.markedAgain(
    responses,
    rangeText(given, language, words),
    rangeText(gives, language, words),
  );
  const of = [
    ...(isOfTest ? [item] : []),
    ...(isOneOfSeveral ? [outcome] : []),
  ];
  return <p>{[...of, said].join(": ")}</p>;
}

/**
 * What is corrected, when, and by whom, and, where a rescoring with it would
 * be refused, why.
 */
function CorrectedNote({
  content,
  isOpen,
}: {
  readonly content: CorrectedContent;
  /** Whether candidates may still begin. */
  readonly isOpen: boolean;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const language = useLanguage();
  const list = new Intl.ListFormat(language);
  const { scoring, differences, corrected_by: name } = content;
  const { marks_in_other_ranges: marked = [], annulled_in: annulled } = content;
  const reworded = (content.items ?? [])
    .filter(({ changes }) => changes?.includes("text") === true)
    .map(({ title }) => title);
  const kinds = {
    item: words.correctedQuestion,
    stimulus: words.correctedPassage,
    section: words.correctedSet,
    test: words.correctedTest,
  };
  const kind =
    scoring === undefined
      ? kinds[content.kind]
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
      <Changed content={content} />
      <Brought content={content} />
      {isReworded(content) ? <p>{words.answeredBefore}</p> : null}
      {reworded.length === 0 ? null : (
        <p>{words.answeredBeforeOf(quoted(reworded, language))}</p>
      )}
      {marked.map((marks) => (
        <MarkedAgain
          key={[marks.item, marks.outcome, marks.given.maximum].join(" ")}
          marks={marks}
          isOfTest={content.kind === "test"}
          isOneOfSeveral={marked.some(
            ({ item, outcome }) =>
              item === marks.item && outcome !== marks.outcome,
          )}
        />
      ))}
      {differences.length === 0 ? null : isWaitingPassage(content) ? (
        <p>{words.passageReaches}</p>
      ) : goesWithTest(content) ? (
        <p>
          {differences.some(({ kind: what }) => what === "passage")
            ? words.passageChanged
            : words.pointsChanged}
        </p>
      ) : (
        <>
          <p>
            {words.cannotBeUsed(
              list.format(
                differences.map((difference) =>
                  lacksPassMark(difference)
                    ? words.passMarkMissing
                    : words.differences[difference.kind](difference.place),
                ),
              ),
            )}
          </p>
          {differences.some(lacksPassMark) ? (
            <p>{words.everyonePasses}</p>
          ) : null}
          {isOpen ? <p>{words.goesOnWithEarlier}</p> : null}
        </>
      )}
    </>
  );
}

/** What the row of `content` says, but how many marks are given, which grows. */
function saidOf(content: CorrectedContent): string {
  return JSON.stringify({ ...content, marks_in_other_ranges: undefined });
}

/** What a button of the list was pressed for. */
interface Chosen {
  readonly content: CorrectedContent;
  /** When the last rescoring had ended that the page knew of. */
  readonly endedAt: string | undefined;
}

/**
 * Says that nothing was rescored with `chosen`, since somebody else was first,
 * and, once their rescoring has ended, who that was, with what, and why.
 */
function Overtaken({
  chosen: { content, endedAt },
  examination,
}: {
  readonly chosen: Chosen;
  readonly examination: ExaminationInFull;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const cause = useCause();
  const { last_rescoring: last, rescoring } = examination;
  const since = last?.ended_at === endedAt ? [] : (last?.rescored_with ?? []);
  const causes = since.filter(
    ({ id, kind }) =>
      id === content.id || kind === "test" || content.kind === "test",
  );
  return (
    <OfRows>
      <Notice tone="error">
        <p>
          {[
            words.changedMeanwhile,
            ...causes.map(cause),
            ...(rescoring === undefined ? [] : [words.rescoredBySomebody]),
            words.shownAsNow,
          ].join(" ")}
        </p>
      </Notice>
    </OfRows>
  );
}

/**
 * Asks why the examination `id` is rescored with `content`, and rescores it,
 * unless somebody else has changed since what the list says of `content`.
 */
function Asking({
  id,
  content,
  passages,
  onClose,
  onRescored,
  onOvertaken,
}: {
  readonly id: string;
  readonly content: CorrectedContent;
  /** The titles of the corrected passages that are not in force. */
  readonly passages: readonly string[];
  readonly onClose: () => void;
  readonly onRescored: () => void;
  /** Is told that `content` is not any more what its row says. */
  readonly onOvertaken: () => void;
}): ReactNode {
  const { cancel } = useStrings();
  const words = examinationsStrings.useStrings().results;
  const { asking } = words;
  const language = useLanguage();
  const { id: corrected, kind, title, version, scoring, items = [] } = content;
  const { passages: brought = [], other_files: hasOtherFiles } = content;
  // Only a test brings passages, and with them alone it changes no score.
  const presents =
    brought.length > 0 && scoring === undefined && items.length === 0;
  const rescoring = useOperation();
  const [reason, setReason] = useState("");
  const [name, pointer] =
    kind === "test"
      ? [{ test_version: version }, "/test_version"]
      : [{ item: corrected, version }, "/version"];
  /** Whether the list says of it what its row did. */
  const isAsTold = () =>
    isStill(
      readEvery<CorrectedContent>(`/v1/examinations/${id}/corrected-content`),
      (every) =>
        every.some(
          (listed) =>
            listed.annulled_in === undefined &&
            listed.id === corrected &&
            saidOf(listed) === saidOf(content),
        ),
    );
  const rescore = async () => {
    const answer = await rescoring.answerTo<RescoredExamination>(
      "POST",
      `/v1/examinations/${id}/rescoring`,
      { body: { ...name, reason }, isAsTold },
    );
    if (answer?.ok === true) {
      onRescored();
    } else if (
      answer?.isOvertaken === true ||
      detailsAt(answer, pointer).length > 0
    ) {
      onOvertaken();
    }
  };
  return (
    <Modal
      title={
        presents
          ? asking.ofPassages(quoted(brought, language))
          : asking.title(title)
      }
      onCancel={onClose}
    >
      <Form operation={rescoring} rules={asking.rules} onSubmit={rescore}>
        {presents ? (
          <>
            <p>{words.passageReaches}</p>
            {hasOtherFiles === true ? <p>{words.otherFiles}</p> : null}
          </>
        ) : (
          <Brought content={content} />
        )}
        {kind === "item" && passages.length > 0 ? (
          <p>{asking.withoutPassages(quoted(passages, language))}</p>
        ) : null}
        <TextField
          label={words.reason}
          description={
            presents
              ? asking.passageReasonDescription
              : asking.reasonDescription
          }
          name="reason"
          lines={REASON_LINES}
          isRequired
          value={reason}
          onChange={setReason}
          {...errorAt(rescoring.refusal, asking.rules, "/reason")}
        />
        <LackingResult examination={id} refusal={rescoring.refusal} />
        <div className="provatia-dialog-actions">
          <Button type="submit" variant="primary">
            {presents ? words.usePassage : words.rescore}
          </Button>
          <Button onPress={onClose}>{cancel}</Button>
        </div>
      </Form>
    </Modal>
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
  const { results: words, examinations } = examinationsStrings.useStrings();
  const path = `/v1/examinations/${id}`;
  const examination = useLoaded<ExaminationInFull>(path);
  const corrected = usePages<CorrectedContent>(`${path}/corrected-content`);
  const [chosen, setChosen] = useState<Chosen>();
  const [overtaken, setOvertaken] = useState<Chosen>();
  const storing = useOperation({ isOfRows: true });
  const navigate = useNavigate();
  const atWork = useScoresAtWork(examination.value);
  useWorkOnScores(atWork && "scores", examination, corrected.reload);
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
  const readsContent = scopes.includes("content:read");
  const { test, state, last_rescoring: last } = examination.value;
  const isOpen = state === "published";
  /** Has the test hold the corrected `passage`, and asks why it is used. */
  const use = async ({ id: passage, title, version }: CorrectedContent) => {
    setOvertaken(undefined);
    const stored = await storeCorrected(storing, { test }, [
      {
        id: passage,
        kind: "stimulus",
        title,
        version: version - 1,
        latest_version: version,
      },
    ]);
    if (stored === undefined) {
      return;
    }
    const listed = await storing.send<ListPage<CorrectedContent>>(
      "GET",
      `${path}/corrected-content`,
    );
    corrected.reload();
    const content = listed?.value.data.find(
      ({ kind, differences }) => kind === "test" && differences.length === 0,
    );
    setChosen(content && { content, endedAt: last?.ended_at });
  };
  const toTest = (
    <ActionLink to={`/item-bank/${test}`}>{words.openQuestions}</ActionLink>
  );
  /** Leads to the page of the question `content`, which annuls it. */
  const toQuestion = ({ id: question, title }: CorrectedContent) => (
    <ActionLink
      to={`/item-bank/${question}`}
      label={words.openQuestionOf(title)}
    >
      {words.openQuestion}
    </ActionLink>
  );
  const actionOf = (content: CorrectedContent) => {
    if (content.annulled_in !== undefined) {
      return undefined;
    }
    if (content.differences.length === 0) {
      return (
        <Button
          label={words.rescoreWith(content.title)}
          onPress={() => {
            setOvertaken(undefined);
            setChosen({ content, endedAt: last?.ended_at });
          }}
        >
          {words.rescore}
        </Button>
      );
    }
    if (isWaitingPassage(content)) {
      return scopes.includes("content:write") ? (
        <Button
          label={words.usePassageOf(content.title)}
          onPress={() => use(content)}
        >
          {words.usePassage}
        </Button>
      ) : (
        <p>{examinations.authorCorrects}</p>
      );
    }
    if (goesWithTest(content)) {
      return readsContent ? toTest : undefined;
    }
    return isOpen && scopes.includes("examinations:write") ? (
      <ActionLink to={`/examinations/new?like=${id}`}>
        {examinations.makeLike}
      </ActionLink>
    ) : undefined;
  };
  const actionsOf = (content: CorrectedContent) => {
    const action = actionOf(content);
    const mayAnnul = content.annulled_in !== undefined || isReworded(content);
    return mayAnnul && readsContent ? (
      <>
        {action}
        {toQuestion(content)}
      </>
    ) : (
      action
    );
  };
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
      {overtaken === undefined ? null : (
        <Overtaken chosen={overtaken} examination={examination.value} />
      )}
      <RefusalNotice refusal={storing.refusal} isOfRows />
      {chosen === undefined ? null : (
        <Asking
          id={id}
          content={chosen.content}
          passages={corrected.rows.flatMap(({ kind, title, passages }) =>
            kind === "stimulus" ? [title] : (passages ?? []),
          )}
          onClose={() => setChosen(undefined)}
          onRescored={() => navigate(parent.to)}
          onOvertaken={() => {
            setChosen(undefined);
            setOvertaken(chosen);
            examination.reload();
            corrected.reload();
          }}
        />
      )}
      <section className="staff-section">
        <h2>{words.changedSince}</h2>
        <Listing
          label={words.changedSince}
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
              actions={actionsOf(content)}
            >
              <CorrectedNote content={content} isOpen={isOpen} />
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
