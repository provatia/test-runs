/**
 * The scores of the test that are given from outside it: those the result
 * awaits, and, for who may change results, the form that gives one its CAT
 * engine left out a value or says that there is none, and the way to the
 * screen of the candidate, where one from elsewhere is entered
 * (`specs/platform/staff-interface/results` "Score from outside the test").
 */
import type { ResultOfOneAttempt, Scope } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { actorName, useActorNames } from "../../../api/actor-names.tsx";
import { type Read, useOperation } from "../../../api/operation.ts";
import { errorAt } from "../../../api/refusal.tsx";
import { Button, TextField } from "../../../components/index.ts";
import { ConfirmedButton } from "../../../forms/confirmed-button.tsx";
import { useSentDraft } from "../../../forms/drafts.tsx";
import { numberKeys } from "../../../forms/number-keys.ts";
import {
  enteredDecimal,
  enteredPoints,
} from "../../../language/entered-number.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { ActionLink } from "../../../navigation/routing.tsx";
import { useToast } from "../../../toast.tsx";
import { calledOf, type NeededScore } from "../needs.tsx";
import { SavedForm } from "../saved-form.tsx";
import { shownValue } from "./values.tsx";

/** A score of the test that its CAT engine sets. */
export type EngineOutcome = ResultOfOneAttempt["engine_outcomes"][number];

/** The screen of the candidate of `result`, which changes what they hold. */
export function candidateOf({
  examination,
  entry,
}: ResultOfOneAttempt): string {
  return `/examinations/${examination}/candidates/${entry}`;
}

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
 * The form that gives `outcome` of `result` a value, or none, with the reason
 * where the candidate has the result.
 */
export function OutcomeForm({
  result,
  read,
  outcome,
  name,
  onGiven,
  onCancel,
}: {
  readonly result: ResultOfOneAttempt;
  /** What `result` was read as. */
  readonly read: Read;
  readonly outcome: EngineOutcome;
  /** What the score is called. */
  readonly name: string;
  readonly onGiven: () => void;
  /** Leaves the form without a change, where it stands over the page. */
  readonly onCancel?: () => void;
}): ReactNode {
  const { cancel, actors } = useStrings();
  const language = useLanguage();
  const names = useActorNames();
  const { attempt, revisions } = result;
  const isReleased = result.released_at !== undefined;
  /** How many revisions there were when the form was last sent. */
  const [known, setKnown] = useState(revisions.length);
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
  const isIt = (one: { readonly identifier: string }) =>
    one.identifier === identifier;
  const first = revisions
    .slice(known)
    .findLast(({ given }) => given.some(isIt));
  const by = first?.given_by;
  const rules = {
    "/value": mayBeThousands ? areaStrings.marking.typedValueRule : rule,
    "/reason": results.correctionRules["/reason"],
    ...(first === undefined || by === undefined
      ? {}
      : {
          precondition_failed: results.changedFirst(
            actorName(by, names, actors) ?? by,
            shownValue(first.given.find(isIt)?.after, language, results),
            first.reason,
          ),
        }),
  };
  const give = async (given: unknown) => {
    setKnown(revisions.length);
    const answer = await giving.send(
      "PUT",
      `/v1/attempts/${attempt}/result/outcomes/${encodeURIComponent(identifier)}`,
      {
        body: { value: given, ...(isReleased ? { reason } : {}) },
        changes: read,
      },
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
          <ConfirmedButton
            variant="text"
            label={words.leaveOut}
            name={words.leaveOutOf(name)}
            confirmation={{
              title: words.leaveOutTitle(name),
              consequences: words.leaveOutConsequences,
            }}
            onConfirm={() => save(() => give(null))}
          />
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
          inputMode={numberKeys(type === "integer", outcome.minimum)}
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
  read,
  needed,
  scopes,
  onGiven,
}: {
  readonly result: ResultOfOneAttempt;
  /** What `result` was read as. */
  readonly read: Read;
  /** The scores that the test needs from elsewhere. */
  readonly needed: readonly NeededScore[];
  readonly scopes: readonly Scope[];
  readonly onGiven: () => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().results.engine;
  const list = new Intl.ListFormat(useLanguage());
  /** The score whose form stays, since a colleague gave it one first. */
  const [taken, setTaken] = useState<string>();
  const awaited = result.engine_outcomes.filter((outcome) => outcome.awaited);
  const entered = result.engine_outcomes.filter(
    (outcome) => outcome.awaited || outcome.identifier === taken,
  );
  // A result that waits for something else shows no score that was given.
  const missing = needed.filter(
    ({ identifier }) =>
      result.status === "awaiting_outcome" &&
      result.outcomes.some(
        (one) => one.identifier === identifier && one.value === undefined,
      ),
  );
  const names = [...awaited, ...missing].map(calledOf);
  // A cancelled result waits for nothing.
  return (names.length === 0 && entered.length === 0) ||
    result.status === "cancelled" ? null : (
    <section className="staff-section">
      <h2>{words.heading}</h2>
      {names.length === 0 ? null : <p>{words.awaited(list.format(names))}</p>}
      {scopes.includes("results:write") ? (
        <>
          {entered.map((outcome) => (
            <OutcomeForm
              key={outcome.identifier}
              result={result}
              read={{
                ...read,
                renew: () => {
                  setTaken(outcome.identifier);
                  return read.renew();
                },
              }}
              outcome={outcome}
              name={calledOf(outcome)}
              onGiven={() => {
                setTaken(undefined);
                onGiven();
              }}
            />
          ))}
          {missing.length === 0 ? null : (
            <div className="staff-actions">
              <ActionLink to={candidateOf(result)}>
                {words.atCandidate}
              </ActionLink>
            </div>
          )}
        </>
      ) : null}
    </section>
  );
}
