/**
 * The scores of a result. Those the candidate reads come first, with their
 * rank, since who answers a candidate looks for them; the others of the test
 * stand apart. A score from outside the test is changed from beside it.
 */
import type {
  CandidateOutcome,
  ExaminationInFull,
  ResultOfOneAttempt,
  Scope,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import type { Read } from "../../../api/operation.ts";
import { Button, Modal, Row, Rows } from "../../../components/index.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { ActionLink } from "../../../navigation/routing.tsx";
import {
  candidateOf,
  type EngineOutcome,
  OutcomeForm,
} from "./engine-outcomes.tsx";
import { shownValue } from "./values.tsx";

/** A line of the list: a score, or the rank. */
interface Line {
  readonly id: string;
  readonly name: string;
  readonly value: string;
  /** The score of a CAT engine that it is, where it may be changed. */
  readonly changeable?: EngineOutcome | undefined;
  /** Whether a CAT engine computed it before a rescoring changed an answer. */
  readonly isOutdated?: boolean | undefined;
  /** The screen that changes it, where it is from elsewhere. */
  readonly changedAt?: string | undefined;
}

/** The scores of `result`, those its candidate reads or the others. */
export function Scores({
  areRead,
  result,
  read: readAs,
  examination,
  scopes,
  onChanged,
}: {
  readonly areRead: boolean;
  readonly result: ResultOfOneAttempt;
  /** What `result` was read as. */
  readonly read: Read;
  /** The examination, once it is read. */
  readonly examination: ExaminationInFull | undefined;
  readonly scopes: readonly Scope[];
  readonly onChanged: () => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const language = useLanguage();
  const number = new Intl.NumberFormat(language);
  const [changing, setChanging] = useState<Line>();
  const { candidate_outcomes: read, engine_outcomes: fromOutside } = result;
  const mayChange =
    scopes.includes("results:write") && result.status !== "cancelled";
  const scores: readonly CandidateOutcome[] = areRead
    ? read
    : result.outcomes.filter(
        ({ identifier }) => !read.some((one) => one.identifier === identifier),
      );
  const lines = scores.map(({ identifier, label, value, maximum }): Line => {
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
        (identifier === "SCORE" ? words.total : identifier),
      value:
        value === undefined && result.status !== "cancelled"
          ? words.awaited
          : shown === undefined
            ? words.noValue
            : maximum === undefined
              ? shown
              : words.scoreOf(shown, number.format(maximum)),
      changeable: mayChange && outside?.awaited === false ? outside : undefined,
      isOutdated: outside?.outdated,
      changedAt:
        mayChange && elsewhere !== undefined && value !== undefined
          ? candidateOf(result)
          : undefined,
    };
  });
  const { rank } = result;
  if (rank && examination?.rank?.shown_to_candidates === areRead) {
    lines.push({
      id: "rank",
      name: words.rank,
      value: words.scoreOf(
        number.format(rank.rank),
        number.format(rank.ranked),
      ),
    });
  }
  if (lines.length === 0) {
    return null;
  }
  const label = !areRead
    ? words.otherScores
    : examination?.candidates_read === "nothing" ||
        result.status === "cancelled"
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
            {line.isOutdated ? (
              <>
                <p>{words.engine.outdated}</p>
                {line.changeable === undefined ? null : (
                  <p>{words.engine.outdatedRemedy(words.engine.change)}</p>
                )}
              </>
            ) : undefined}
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
