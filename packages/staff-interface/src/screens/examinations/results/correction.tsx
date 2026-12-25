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
import type { ReactNode } from "react";

import { useActorNames } from "../../../api/actor-names.tsx";
import { useLoaded } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { errorAt } from "../../../api/refusal.tsx";
import { Button, Select, TextField } from "../../../components/index.ts";
import { useSentDraft } from "../../../forms/drafts.tsx";
import { enteredPoints } from "../../../language/entered-number.ts";
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { useNavigate } from "../../../navigation/routing.tsx";
import { ItemShown } from "../../../shown/item-shown.tsx";
import { useToast } from "../../../toast.tsx";
import { SavedForm } from "../saved-form.tsx";
import { questionName } from "../question.ts";
import { shownScore } from "./attempts.tsx";
import { markedOutcomes, Marks } from "./marks.tsx";
import { ValueList } from "./values.tsx";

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
  onCorrected,
}: {
  readonly given: MarksOfResponse;
  readonly onCorrected: () => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const { correctionRules: rules } = words;
  const correcting = useOperation();
  const outcomes = markedOutcomes(given);
  const { draft, setDraft, isSaving, save } = useSentDraft(
    `correction ${given.response}`,
    NO_CORRECTION,
  );
  const { outcome = outcomes[0] ?? "", value, reason } = draft;
  const change = (entered: Partial<EnteredCorrection>) => {
    setDraft((before) => ({ ...before, ...entered }));
  };
  const { refusal } = correcting;
  const correct = async () => {
    const corrected = await correcting.send(
      "POST",
      `/v1/responses/${given.response}/corrections`,
      { body: { outcome, value: enteredPoints(value), reason } },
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
      onSubmit={() => {
        // The operation shows a refusal, and never rejects.
        save(correct);
      }}
    >
      {outcomes.length < 2 ? null : (
        <Select<string>
          label={words.correctedOutcome}
          value={outcome}
          options={outcomes.map((each) => ({ value: each, label: each }))}
          onChange={(chosen) => {
            change({ outcome: chosen });
          }}
          {...errorAt(refusal, rules, "/outcome")}
        />
      )}
      <TextField
        label={words.correctedValue}
        name="value"
        autoComplete="off"
        isRequired
        value={value}
        onChange={(entered) => {
          change({ value: entered });
        }}
        {...errorAt(refusal, rules, "/value")}
      />
      <TextField
        label={words.reason}
        description={words.correctionReasonDescription}
        name="reason"
        lines={REASON_LINES}
        isRequired
        value={reason}
        onChange={(written) => {
          change({ reason: written });
        }}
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
}: {
  readonly examination: string;
  readonly attempt: string;
  /** What the question is called. */
  readonly question: string;
  readonly answered: AnsweredItem;
  readonly given: MarksOfResponse;
}): ReactNode {
  const strings = useStrings();
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.results;
  const language = useLanguage();
  const names = useActorNames();
  const say = useToast();
  const navigate = useNavigate();
  const marked = markedOutcomes(given);
  return (
    <>
      <ItemShown answered={answered} />
      <section className="staff-section">
        {marked.length === 1 ? (
          <p className="staff-said">
            {shownScore(answered.outcomes, language, areaStrings)}
          </p>
        ) : (
          <ValueList
            attempt={attempt}
            values={Object.fromEntries(
              answered.outcomes
                .filter(({ identifier }) => marked.includes(identifier))
                .map(({ identifier, value }) => [identifier, value]),
            )}
          />
        )}
        <Marks question={question} given={given} names={names} heading="h2" />
      </section>
      <section className="staff-section">
        <h2>{words.correct}</h2>
        <p>{words.correctionExplanation}</p>
        {given.state === "settled" ? (
          <CorrectionForm
            given={given}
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
      />
    </Page>
  );
}
