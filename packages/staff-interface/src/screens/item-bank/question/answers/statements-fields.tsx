/** The statements of a question, each judged by one of its columns. */
import type { ReactNode } from "react";

import { useFieldIds } from "../../../../components/field-parts.tsx";
import { RadioGroup } from "../../../../components/index.ts";
import { Details } from "../../../../forms/form.tsx";
import { questionStrings } from "../../../../locales/part-strings.ts";
import { useNamed } from "../said.tsx";
import { MAX_OPTIONS, withOption, written } from "./asked.ts";
import { Lines } from "./lines.tsx";
import { namingAfter } from "./identifiers.ts";
import type { AnswersProps } from "./props.ts";
import { MAX_COLUMNS } from "./statements.ts";

/** The statements and the columns of `draft`. */
export function Statements({
  draft: { language, columns, statements, spent },
  place,
  faults,
  onChange,
}: AnswersProps): ReactNode {
  const words = questionStrings.useStrings();
  const ids = useFieldIds();
  const named = useNamed(language);
  const judgements = written(columns).map(({ id, text }) => ({
    value: id,
    ...named(text),
  }));
  return (
    <>
      <div
        className="provatia-field"
        role="group"
        aria-labelledby={ids.control}
        aria-describedby={ids.description}
      >
        <span id={ids.control} className="provatia-field-label">
          {words.statements}
        </span>
        <span id={ids.description} className="provatia-field-description">
          {words.statementsDescription}
        </span>
        <Lines
          name="statement"
          place={place}
          lines={statements}
          language={language}
          faults={faults}
          least={1}
          most={MAX_OPTIONS}
          label={words.statement}
          addLabel={words.addStatement}
          after={({ id, right }, number) => (
            <div id={place(`judged-${id}`)} className="staff-question-judged">
              <RadioGroup
                label={words.judged(number)}
                isLabelHidden
                isRow
                options={judgements}
                value={right}
                onChange={(chosen) => {
                  onChange({
                    statements: statements.map((statement) =>
                      statement.id === id
                        ? { ...statement, right: chosen }
                        : statement,
                    ),
                  });
                }}
                {...faults.at(place(`judged-${id}`))}
              />
            </div>
          )}
          onChange={(changed) => onChange({ statements: changed })}
          onAdd={() => {
            onChange({
              statements: withOption(
                statements,
                [...columns.map(({ id }) => id), ...(spent ?? [])],
                namingAfter(spent),
              ),
            });
          }}
        />
      </div>
      <Details
        label={words.columns}
        value={judgements.map(({ label }) => label).join(" \u00b7 ")}
        refusal={undefined}
      >
        <Lines
          name="column"
          place={place}
          lines={columns}
          language={language}
          faults={faults}
          least={2}
          most={MAX_COLUMNS}
          label={words.column}
          addLabel={words.addColumn}
          onChange={(changed) => onChange({ columns: changed })}
          onAdd={() => {
            // A column that was removed is still named by what it was right for.
            onChange({
              columns: withOption(
                columns,
                [
                  ...statements.flatMap(({ id, right }) => [id, right]),
                  ...(spent ?? []),
                ],
                namingAfter(spent),
              ),
            });
          }}
        />
      </Details>
    </>
  );
}
