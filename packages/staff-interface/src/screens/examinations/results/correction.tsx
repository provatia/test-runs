/**
 * Correcting a score that markers gave, as when an appeal is upheld: the
 * marks of the response are shown, and stay, and the score entered takes
 * the place of the one they gave.
 */
import type {
  AnsweredItem,
  MarksOfResponse,
  ResultOfOneAttempt,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { actorName, useActorNames } from "../../../api/actor-names.tsx";
import { useLoaded } from "../../../api/loading.ts";
import { type Read, useOperation } from "../../../api/operation.ts";
import { errorAt } from "../../../api/refusal.tsx";
import { Button, Select, TextField } from "../../../components/index.ts";
import { useSentDraft } from "../../../forms/drafts.tsx";
import { ItemShown } from "../../../item/item-shown.tsx";
import { enteredPoints } from "../../../language/entered-number.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { useNavigate } from "../../../navigation/routing.tsx";
import { useToast } from "../../../toast.tsx";
import { questionName } from "../question.ts";
import { SavedForm } from "../saved-form.tsx";
import { shownScore } from "./attempts.tsx";
import { type MarkedLabels, markedOutcomes, Marks } from "./marks.tsx";
import { inItsRange, shownValue } from "./values.tsx";

/** The lines a reason starts with. */
const REASON_LINES = 3;

/** A correction as it is entered. */
interface EnteredCorrection {
  /** The outcome corrected, or none chosen, which is the first. */
  readonly outcome: string | undefined;
  readonly value: string;
  readonly reason: string;
}

/** A correction of which nothing is entered. */
const NO_CORRECTION: EnteredCorrection = {
  outcome: undefined,
  value: "",
  reason: "",
};

/** The form that corrects a score of the response `given` holds. */
function CorrectionForm({
  given,
  labels,
  read,
  onCorrected,
}: {
  readonly given: MarksOfResponse;
  readonly labels: MarkedLabels;
  /** What `given` was read as. */
  readonly read: Read;
  readonly onCorrected: () => void;
}): ReactNode {
  const { actors } = useStrings();
  const words = examinationsStrings.useStrings().results;
  const number = new Intl.NumberFormat(useLanguage());
  const names = useActorNames();
  const correcting = useOperation();
  const outcomes = markedOutcomes(given);
  /** How many corrections there were when the form was last sent. */
  const [known, setKnown] = useState(given.corrections.length);
  const { draft, setDraft, isSaving, save } = useSentDraft(
    `correction ${given.response}`,
    NO_CORRECTION,
  );
  const { outcome = outcomes[0] ?? "", value, reason } = draft;
  const change = (entered: Partial<EnteredCorrection>) => {
    setDraft((before) => ({ ...before, ...entered }));
  };
  const { refusal } = correcting;
  const first = given.corrections
    .slice(known)
    .findLast((correction) => correction.outcome === outcome);
  const rules = {
    ...words.correctionRules,
    ...(first === undefined
      ? {}
      : {
          precondition_failed: words.changedFirst(
            actorName(first.corrected_by, names, actors) ?? first.corrected_by,
            number.format(first.value),
            first.reason,
          ),
        }),
  };
  const correct = async () => {
    setKnown(given.corrections.length);
    const corrected = await correcting.send(
      "POST",
      `/v1/responses/${given.response}/corrections`,
      {
        body: { outcome, value: enteredPoints(value), reason },
        changes: read,
      },
    );
    if (corrected !== undefined) {
      onCorrected();
    }
    return corrected !== undefined;
  };
  return (
    <SavedForm
      layout="column"
      operation={correcting}
      rules={rules}
      isSaving={isSaving}
      buttons={
        <Button variant="primary" type="submit">
          {words.correct}
        </Button>
      }
      onSubmit={() => save(correct)}
    >
      {outcomes.length < 2 ? null : (
        <Select<string>
          label={words.correctedOutcome}
          value={outcome}
          options={outcomes.map((each) => ({
            value: each,
            label: labels[each] ?? each,
          }))}
          onChange={(chosen) => change({ outcome: chosen })}
          {...errorAt(refusal, rules, "/outcome")}
        />
      )}
      <TextField
        label={words.correctedValue}
        name="value"
        autoComplete="off"
        isRequired
        value={value}
        onChange={(entered) => change({ value: entered })}
        {...errorAt(refusal, rules, "/value")}
      />
      <TextField
        label={words.reason}
        description={words.correctionReasonDescription}
        name="reason"
        lines={REASON_LINES}
        isRequired
        value={reason}
        onChange={(written) => change({ reason: written })}
        {...errorAt(refusal, rules, "/reason")}
      />
    </SavedForm>
  );
}

/** The question `answered`, the score it has, its marks, and the form. */
function ItemCorrection({
  examination,
  attempt,
  question,
  answered,
  given,
  read,
}: {
  readonly examination: string;
  readonly attempt: string;
  /** What the question is called. */
  readonly question: string;
  readonly answered: AnsweredItem;
  readonly given: MarksOfResponse;
  /** What `given` was read as. */
  readonly read: Read;
}): ReactNode {
  const strings = useStrings();
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.results;
  const language = useLanguage();
  const names = useActorNames();
  const say = useToast();
  const navigate = useNavigate();
  const marked = answered.outcomes.filter(({ identifier }) =>
    markedOutcomes(given).includes(identifier),
  );
  const labels = Object.fromEntries(
    marked.flatMap(({ identifier, label }) =>
      label === undefined ? [] : [[identifier, label]],
    ),
  );
  return (
    <>
      <ItemShown answered={answered} files={`/v1/attempts/${attempt}/files`} />
      <section className="staff-section">
        {marked.map(({ identifier }) => identifier).join() === "SCORE" ? (
          <p className="staff-said">
            {shownScore(answered.outcomes, language, areaStrings)}
          </p>
        ) : (
          <ul className="staff-list">
            {marked.map((outcome) => {
              const { identifier, label = identifier, value } = outcome;
              const shown = shownValue(value, language, words);
              return shown === undefined ? null : (
                <li key={identifier}>
                  {label} {inItsRange(shown, outcome, language, words)}
                </li>
              );
            })}
          </ul>
        )}
        <Marks
          question={question}
          given={given}
          labels={labels}
          names={names}
          heading="h2"
        />
      </section>
      <section className="staff-section">
        <h2>{words.correct}</h2>
        <p>{words.correctionExplanation}</p>
        {given.state === "settled" ? (
          <CorrectionForm
            given={given}
            labels={labels}
            read={read}
            onCorrected={() => {
              say(words.corrected);
              navigate(`/examinations/${examination}/results/${attempt}`);
            }}
          />
        ) : (
          <p>{strings.problems.response_not_settled}</p>
        )}
      </section>
    </>
  );
}

/**
 * The screen that corrects a score of the response `response`, in the
 * result of the attempt `attempt`.
 */
export function CorrectionScreen({
  examination,
  attempt,
  response,
}: {
  readonly examination: string;
  readonly attempt: string;
  readonly response: string;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.results;
  const result = useLoaded<ResultOfOneAttempt>(
    `/v1/attempts/${attempt}/result`,
  );
  const marks = useLoaded<MarksOfResponse>(`/v1/responses/${response}/marks`);
  const parent = {
    to: `/examinations/${examination}/results/${attempt}`,
    title: result.value === undefined ? words.title : result.value.name,
  };
  const item = result.value?.items.find((each) => each.response === response);
  const answered = useLoaded<AnsweredItem>(
    item === undefined
      ? undefined
      : `/v1/attempts/${attempt}/result/items/${encodeURIComponent(item.key)}`,
  );
  if (
    item === undefined ||
    marks.value === undefined ||
    answered.value === undefined
  ) {
    return (
      <UnreadPage
        title={words.correct}
        parent={parent}
        refusal={result.refusal ?? marks.refusal ?? answered.refusal}
      />
    );
  }
  const question = questionName({ ...answered.value, ...item }, areaStrings);
  return (
    <Page title={words.correctionOf(question)} parent={parent}>
      <ItemCorrection
        examination={examination}
        attempt={attempt}
        question={question}
        answered={answered.value}
        given={marks.value}
        read={{
          tag: marks.tag,
          renew: async () => {
            await Promise.all([marks.renew(), answered.renew()]);
          },
        }}
      />
    </Page>
  );
}
