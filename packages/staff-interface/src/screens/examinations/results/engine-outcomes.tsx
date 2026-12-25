/**
 * The scores of the test that are given from outside it: those the result
 * awaits, and, for who may change results, the form that gives one a value or
 * says that there is none (`specs/platform/results` "Giving a score from
 * outside the test").
 */
import type { ResultOfOneAttempt, Scope } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useOperation } from "../../../api/operation.ts";
import { errorAt } from "../../../api/refusal.tsx";
import { Button, TextField } from "../../../components/index.ts";
import { useSentDraft } from "../../../forms/drafts.tsx";
import {
  enteredDecimal,
  enteredPoints,
} from "../../../language/entered-number.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { useToast } from "../../../toast.tsx";
import { SavedForm } from "../saved-form.tsx";

/** A score of the test that is given from outside it. */
export type EngineOutcome = ResultOfOneAttempt["engine_outcomes"][number];

/** What a score of `outcome` must be, as far as the test declares it. */
function useRule({ number_type: type, minimum, maximum }: EngineOutcome) {
  const words = examinationsStrings.useStrings().results.engine;
  const number = new Intl.NumberFormat(useLanguage(), {
    maximumFractionDigits: 20,
  });
  return words.rule(
    type === "integer",
    minimum === undefined ? undefined : number.format(minimum),
    maximum === undefined ? undefined : number.format(maximum),
  );
}

/** The least number that is written with a mark between its thousands. */
const THOUSAND = 1000;

/** The lines a reason starts with. */
const REASON_LINES = 3;

/**
 * The form that gives `outcome` of the attempt `attempt` a value, or none,
 * with the reason where the candidate has the result.
 */
export function OutcomeForm({
  attempt,
  outcome,
  name,
  isReleased,
  onGiven,
  onCancel,
}: {
  readonly attempt: string;
  readonly outcome: EngineOutcome;
  /** What the score is called. */
  readonly name: string;
  readonly isReleased: boolean;
  readonly onGiven: () => void;
  /** Leaves the form without a change, where it stands over the page. */
  readonly onCancel?: () => void;
}): ReactNode {
  const { cancel } = useStrings();
  const areaStrings = examinationsStrings.useStrings();
  const { results } = areaStrings;
  const words = results.engine;
  const say = useToast();
  const giving = useOperation();
  const { identifier, number_type: type, maximum = THOUSAND } = outcome;
  // An ability may have more decimals than a score.
  const mayBeThousands = maximum >= THOUSAND;
  const { draft, setDraft, isSaving, save } = useSentDraft(
    `outcome ${attempt} ${identifier}`,
    { value: "", reason: "" },
  );
  const { value, reason } = draft;
  const rule = useRule(outcome);
  const rules = {
    "/value": mayBeThousands ? areaStrings.marking.typedValueRule : rule,
    "/reason": results.correctionRules["/reason"],
  };
  const give = async (given: unknown) => {
    const answer = await giving.send(
      "PUT",
      `/v1/attempts/${attempt}/result/outcomes/${encodeURIComponent(identifier)}`,
      { body: { value: given, ...(isReleased ? { reason } : {}) } },
    );
    if (answer !== undefined) {
      say(given === null ? words.isLeftOut(name) : words.isGiven(name));
      onGiven();
    }
    return answer !== undefined;
  };
  return (
    <SavedForm
      layout="column"
      operation={giving}
      rules={rules}
      isSaving={isSaving}
      buttons={
        <div className="staff-actions">
          {type === undefined ? null : (
            <Button type="submit" label={words.giveOf(name)}>
              {words.give}
            </Button>
          )}
          <Button
            variant="text"
            label={words.leaveOutOf(name)}
            onPress={() => save(() => give(null))}
          >
            {words.leaveOut}
          </Button>
          {onCancel === undefined ? null : (
            <Button onPress={onCancel}>{cancel}</Button>
          )}
        </div>
      }
      onSubmit={() => {
        // An empty field is no number, which is not the choice of none.
        if (value.trim() === "") {
          giving.refuse("/value");
          return;
        }
        save(() =>
          give((mayBeThousands ? enteredPoints : enteredDecimal)(value)),
        );
      }}
    >
      {type === undefined ? null : (
        <TextField
          label={name}
          description={rule}
          name={identifier}
          autoComplete="off"
          value={value}
          onChange={(entered) => setDraft({ value: entered, reason })}
          {...errorAt(giving.refusal, rules, "/value")}
        />
      )}
      {isReleased ? (
        <TextField
          label={results.reason}
          description={results.correctionReasonDescription}
          name="reason"
          lines={REASON_LINES}
          isRequired
          value={reason}
          onChange={(written) => setDraft({ value, reason: written })}
          {...errorAt(giving.refusal, rules, "/reason")}
        />
      ) : null}
    </SavedForm>
  );
}

/** The scores from outside the test that `result` awaits, where it does. */
export function AwaitedScores({
  result,
  scopes,
  onGiven,
}: {
  readonly result: ResultOfOneAttempt;
  readonly scopes: readonly Scope[];
  readonly onGiven: () => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().results.engine;
  const list = new Intl.ListFormat(useLanguage());
  const awaited = result.engine_outcomes.filter((outcome) => outcome.awaited);
  const nameOf = ({ identifier, label }: EngineOutcome) => label ?? identifier;
  return awaited.length === 0 ? null : (
    <section className="staff-section">
      <h2>{words.heading}</h2>
      <p>{words.awaited(list.format(awaited.map(nameOf)))}</p>
      {!scopes.includes("results:write") || result.status === "cancelled"
        ? null
        : awaited.map((outcome) => (
            <OutcomeForm
              key={outcome.identifier}
              attempt={result.attempt}
              outcome={outcome}
              name={nameOf(outcome)}
              isReleased={result.released_at !== undefined}
              onGiven={onGiven}
            />
          ))}
    </section>
  );
}
