/**
 * The scores of a result. Those the candidate reads come first, with their
 * rank, since who answers a candidate looks for them; the others of the test
 * stand apart, but for one that is another over again, as that of the only
 * section is, unless it is told in points beside a total out of 100. A
 * standardised score says how it was computed, and a score from outside the
 * test is changed from beside it.
 */
import type {
  CandidateOutcome,
  ExaminationInFull,
  ResultOfOneAttempt,
  Scope,
  Test,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import type { Read } from "../../../api/operation.ts";
import { Button, Modal, Row, Rows } from "../../../components/index.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { ActionLink } from "../../../navigation/routing.tsx";
import { shownMoment } from "../../../time/shown.ts";
import { namedOutcomes, ofWholeTest } from "../outcomes.ts";
import { howHeld } from "../standardised.ts";
import {
  candidateOf,
  type EngineOutcome,
  OutcomeForm,
} from "./engine-outcomes.tsx";
import { inItsRange, numberIn, shownValue } from "./values.tsx";

/** A line of the list: a score, or the rank. */
interface Line {
  readonly id: string;
  readonly name: string;
  readonly value: string;
  /**
   * Beside the rank, that it is not final, or when it changed, and whether it
   * is within the cut, or outside it at any rank.
   */
  readonly notes?: readonly string[];
  /** The score of a CAT engine that it is, where it may be changed. */
  readonly changeable?: EngineOutcome | undefined;
  /** Whether a CAT engine computed it before a rescoring changed an answer. */
  readonly isOutdated?: boolean | undefined;
  /** The screen that changes it, where it is from elsewhere. */
  readonly changedAt?: string | undefined;
  /** How it was computed, where it is a standardised cohort score. */
  readonly basis?: string | undefined;
}

/** The scores of `result`, those its candidate reads or the others. */
export function Scores({
  areRead,
  result,
  read: readAs,
  examination,
  test,
  scopes,
  onChanged,
}: {
  readonly areRead: boolean;
  readonly result: ResultOfOneAttempt;
  /** What `result` was read as. */
  readonly read: Read;
  /** The examination, once it is read. */
  readonly examination: ExaminationInFull | undefined;
  /** The test, once it is read, by whoever may. */
  readonly test: Test | undefined;
  readonly scopes: readonly Scope[];
  readonly onChanged: () => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const { scores: called } = useStrings();
  const language = useLanguage();
  const number = new Intl.NumberFormat(language);
  const [changing, setChanging] = useState<Line>();
  const { candidate_outcomes: read, engine_outcomes: fromOutside } = result;
  const mayChange =
    scopes.includes("results:write") && result.status !== "cancelled";
  const declared = test === undefined ? [] : namedOutcomes(test, called);
  const cohortScores = examination?.cohort_scores ?? [];
  // The one that stands, also while the score of another candidate is due.
  const scale = examination?.cohort_scoring?.scales.at(-1)?.compared ?? [];
  const basisOf = ({
    identifier,
    value,
    ...bounds
  }: CandidateOutcome): string | undefined => {
    const score = cohortScores.find(({ target }) => target === identifier);
    const compared = scale.find(({ target }) => target === identifier);
    const source = result.outcomes.find(
      (one) => one.identifier === score?.source,
    );
    const [held, raw] = [numberIn(value), numberIn(source?.value)];
    return score === undefined ||
      compared === undefined ||
      held === undefined ||
      raw === undefined
      ? undefined
      : howHeld(
          score,
          compared,
          {
            ...bounds,
            held,
            raw,
            named: source?.label,
            isLeftOut: result.withdrawn || result.status === "cancelled",
          },
          words.cohort,
          language,
        );
  };
  const lineOf = (outcome: CandidateOutcome): Line => {
    const { identifier, label, value } = outcome;
    const isIt = (one: { readonly identifier: string }) =>
      one.identifier === identifier;
    const outside = fromOutside.find(isIt);
    const elsewhere = examination?.candidate_needs?.scores.find(isIt);
    const shown = shownValue(value, language, words);
    return {
      id: identifier,
      name:
        label ??
        outside?.label ??
        elsewhere?.label ??
        (identifier === "SCORE" ? words.total : declared.find(isIt)?.name) ??
        ofWholeTest(identifier, called) ??
        identifier,
      value:
        value === undefined && result.status !== "cancelled"
          ? words.awaited
          : shown === undefined
            ? words.noValue
            : inItsRange(shown, outcome, language, words),
      changeable: mayChange && outside?.awaited === false ? outside : undefined,
      isOutdated: outside?.outdated,
      changedAt:
        mayChange && elsewhere !== undefined && value !== undefined
          ? candidateOf(result)
          : undefined,
      basis: basisOf(outcome),
    };
  };
  const isRepeated = ({ id }: Line) =>
    declared.some((one) => one.identifier === id && one.isRepeated);
  const ofRead = read.map(lineOf);
  const others = result.outcomes
    .map(lineOf)
    .filter(({ id }) => !ofRead.some((one) => one.id === id));
  const inOrder = [
    ...ofRead,
    ...others.filter((line) => !isRepeated(line)),
    ...others.filter(isRepeated),
  ];
  const lines = areRead
    ? ofRead
    : others.filter(
        (line) =>
          !isRepeated(line) ||
          inOrder.find(({ value }) => value === line.value) === line,
      );
  const { rank } = result;
  if (rank && examination?.rank?.shown_to_candidates === areRead) {
    const { cut: rule } = examination.rank;
    const asked = inOrder.find(({ id }) => id === rule?.eligible);
    lines.push({
      id: "rank",
      name: words.rank,
      value: words.scoreOf(
        number.format(rank.rank),
        number.format(rank.ranked),
      ),
      notes: [
        ...(!rank.final
          ? [words.rankAwaits(rank.to_rank)]
          : rank.changed_at === undefined
            ? []
            : [
                words.placeChanged(
                  shownMoment(rank.changed_at, language),
                  rank.cut !== undefined,
                ),
              ]),
        ...(rank.cut === undefined || rule === undefined
          ? []
          : [
              words.cutRule(rank.cut.within, rule.label),
              ...(rank.cut.eligible || rule.eligible === undefined
                ? []
                : [words.cutAsks(asked?.name ?? rule.eligible)]),
            ]),
      ],
    });
  }
  if (lines.length === 0) {
    return null;
  }
  const label = !areRead
    ? words.otherScores
    : examination?.candidates_read === "nothing" ||
        result.status === "cancelled" ||
        result.withdrawn
      ? words.scores
      : words.candidateReads;
  const close = () => setChanging(undefined);
  return (
    <section className="staff-section">
      <h2>{label}</h2>
      <Rows<Line> label={label} rows={lines} rowKey={({ id }) => id}>
        {(line) => (
          <Row
            title={line.name}
            value={line.value}
            actions={
              line.changedAt !== undefined ? (
                <ActionLink
                  variant="text"
                  to={line.changedAt}
                  label={words.engine.changeOf(line.name)}
                >
                  {words.engine.change}
                </ActionLink>
              ) : line.changeable === undefined ? undefined : (
                <Button
                  variant="text"
                  label={words.engine.changeOf(line.name)}
                  onPress={() => setChanging(line)}
                >
                  {words.engine.change}
                </Button>
              )
            }
          >
            {line.notes !== undefined && line.notes.length > 0 ? (
              line.notes.map((note) => <p key={note}>{note}</p>)
            ) : line.isOutdated ? (
              <>
                <p>{words.engine.outdated}</p>
                {line.changeable === undefined ? null : (
                  <p>{words.engine.outdatedRemedy(words.engine.change)}</p>
                )}
              </>
            ) : line.basis === undefined ? undefined : (
              <p>{line.basis}</p>
            )}
          </Row>
        )}
      </Rows>
      {changing?.changeable === undefined ? null : (
        <Modal title={words.engine.changeOf(changing.name)} onCancel={close}>
          <p>{words.engine.changeConsequence}</p>
          <OutcomeForm
            result={result}
            read={readAs}
            outcome={changing.changeable}
            name={changing.name}
            onGiven={() => {
              close();
              onChanged();
            }}
            onCancel={close}
          />
        </Modal>
      )}
    </section>
  );
}
