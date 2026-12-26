/** The options of a question, of which one is right, or several may be. */
import type { ReactNode } from "react";

import { TextField } from "../../../../components/index.ts";
import { questionStrings } from "../../../../locales/part-strings.ts";
import { type Asked, MAX_OPTIONS, withOption } from "./asked.ts";
import { namingAfter } from "./identifiers.ts";
import type { AnswersProps } from "./props.ts";
import { RightLines } from "./right-lines.tsx";

/** The options of `draft`. */
export function Options({
  draft,
  place,
  faults,
  onChange,
}: AnswersProps): ReactNode {
  const words = questionStrings.useStrings();
  const { kind, language, options, right, rights, hasOptionPoints } = draft;
  const isOne = kind === "one_answer";
  const change = (changed: Asked["options"]) => {
    const isHere = (id: string) => changed.some((option) => option.id === id);
    onChange({
      options: changed,
      rights: rights.filter(isHere),
      ...(right !== undefined && !isHere(right) ? { right: undefined } : {}),
    });
  };
  return (
    <RightLines
      title={words.options}
      description={
        isOne ? words.optionsDescription : words.optionsOfSeveralDescription
      }
      all="options"
      name="option"
      place={place}
      lines={options}
      language={language}
      faults={faults}
      least={2}
      most={MAX_OPTIONS}
      label={words.option}
      addLabel={words.add}
      isOne={isOne}
      rights={isOne ? [right] : rights}
      rightLabel={words.isRight}
      onRight={(id, isRight) => {
        onChange(
          isOne
            ? { right: id }
            : {
                rights: isRight
                  ? [...rights, id]
                  : rights.filter((each) => each !== id),
              },
        );
      }}
      after={({ id, points = "" }, number) =>
        isOne && hasOptionPoints ? (
          <div id={place(`points-${id}`)} className="staff-question-number">
            <TextField
              label={words.pointsOf(number)}
              isLabelHidden
              inputMode="decimal"
              autoComplete="off"
              value={points}
              onChange={(typed) => {
                onChange({
                  options: options.map((option) =>
                    option.id === id ? { ...option, points: typed } : option,
                  ),
                });
              }}
              {...faults.at(place(`points-${id}`))}
            />
          </div>
        ) : null
      }
      onChange={change}
      onAdd={() => {
        const { spent } = draft;
        onChange({ options: withOption(options, spent, namingAfter(spent)) });
      }}
    />
  );
}
