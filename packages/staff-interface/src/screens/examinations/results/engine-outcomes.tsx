/**
 * The scores of the test that its CAT engine sets: what each is, those the
 * result awaits since the engine left them out, and, for who may change
 * results, the form that gives one a value or says that there is none
 * (`specs/platform/results` "Giving an outcome a CAT engine left out").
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
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { useToast } from "../../../toast.tsx";
import { SavedForm } from "../saved-form.tsx";

/** A score of the test that its CAT engine sets. */
type EngineOutcome = ResultOfOneAttempt["engine_outcomes"][number];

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

/** The form that gives `outcome` of the attempt `attempt` a value, or none. */
function OutcomeForm({
  attempt,
  outcome,
  name,
  onGiven,
}: {
  readonly attempt: string;
  readonly outcome: EngineOutcome;
  /** What the score is called. */
  readonly name: string;
  readonly onGiven: () => void;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.results.engine;
  const say = useToast();
  const giving = useOperation();
  const { identifier, number_type: type, maximum = THOUSAND } = outcome;
  // An ability may have more decimals than a score.
  const mayBeThousands = maximum >= THOUSAND;
  const {
    draft: value,
    setDraft: setValue,
    isSaving,
    save,
  } = useSentDraft(`outcome ${attempt} ${identifier}`, "");
  const rule = useRule(outcome);
  const rules = {
    "/value": mayBeThousands ? areaStrings.marking.typedValueRule : rule,
  };
  const give = async (given: unknown) => {
    const answer = await giving.send(
      "PUT",
      `/v1/attempts/${attempt}/result/outcomes/${encodeURIComponent(identifier)}`,
      { body: { value: given } },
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
            onPress={() => {
              // The operation shows a refusal, and never rejects.
              save(() => give(null));
            }}
          >
            {words.leaveOut}
          </Button>
        </div>
      }
      onSubmit={() => {
        // An empty field is no number, which is not the choice of none.
        if (value.trim() === "") {
          giving.refuse("/value");
          return;
        }
        // The operation shows a refusal, and never rejects.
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
          onChange={setValue}
          {...errorAt(giving.refusal, rules, "/value")}
        />
      )}
    </SavedForm>
  );
}

/** The scores of `result` that the CAT engine sets, where it has any. */
export function EngineOutcomes({
  attempt,
  result,
  scopes,
  onGiven,
}: {
  readonly attempt: string;
  readonly result: ResultOfOneAttempt;
  readonly scopes: readonly Scope[];
  readonly onGiven: () => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().results.engine;
  const list = new Intl.ListFormat(useLanguage());
  const outcomes = result.engine_outcomes;
  const awaited = outcomes.filter((outcome) => outcome.awaited);
  const nameOf = ({ identifier, label }: EngineOutcome) => label ?? identifier;
  const isGiver =
    scopes.includes("results:write") && result.status !== "cancelled";
  if (outcomes.length === 0 || (awaited.length === 0 && !isGiver)) {
    return null;
  }
  const forms = (given: readonly EngineOutcome[]) =>
    given.map((outcome) => (
      <OutcomeForm
        key={outcome.identifier}
        attempt={attempt}
        outcome={outcome}
        name={nameOf(outcome)}
        onGiven={onGiven}
      />
    ));
  if (awaited.length === 0) {
    return (
      <details className="staff-details">
        <summary>{words.change}</summary>
        <p>{words.changeConsequence}</p>
        {forms(outcomes)}
      </details>
    );
  }
  return (
    <section className="staff-section">
      <h2>{words.heading}</h2>
      <p>{words.awaited(list.format(awaited.map(nameOf)))}</p>
      {isGiver ? forms(awaited) : null}
    </section>
  );
}
