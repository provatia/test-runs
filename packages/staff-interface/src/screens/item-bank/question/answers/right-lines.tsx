/** Lines of a question of which one is marked right, or several may be. */
import type { ReactNode } from "react";

import {
  describedBy,
  FieldNotes,
  useFieldIds,
} from "../../../../components/field-parts.tsx";
import { Choice } from "../../../../components/index.ts";
import type { DraftOption } from "./asked.ts";
import { Lines, type LinesProps } from "./lines.tsx";

/** The properties of lines of which some are right. */
interface RightLinesProps<Line extends DraftOption> extends Omit<
  LinesProps<Line>,
  "before"
> {
  /** What the lines are, shown over them. */
  readonly title: string;
  readonly description: string;
  /** What the place of all of them is called, which says that none is right. */
  readonly all: string;
  /** Whether one is right, and not several. */
  readonly isOne: boolean;
  /** The `id` of each that is marked right. */
  readonly rights: readonly (string | undefined)[];
  /** What the mark of the line with a number is called. */
  readonly rightLabel: (number: number) => string;
  /** Marks the line `id` right, or no longer. */
  readonly onRight: (id: string, isRight: boolean) => void;
}

/** Lines, each after the mark that makes it right. */
export function RightLines<Line extends DraftOption>({
  title,
  description,
  all,
  isOne,
  rights,
  rightLabel,
  onRight,
  ...lines
}: RightLinesProps<Line>): ReactNode {
  const { place, faults } = lines;
  const ids = useFieldIds();
  const { errorMessage } = faults.at(place(all));
  return (
    <div className="provatia-field">
      <span id={ids.control} className="provatia-field-label">
        {title}
      </span>
      <span id={ids.description} className="provatia-field-description">
        {description}
      </span>
      <div
        id={place(all)}
        role={isOne ? "radiogroup" : "group"}
        aria-labelledby={ids.control}
        aria-describedby={describedBy(ids, description, errorMessage)}
        aria-invalid={isOne && errorMessage !== undefined ? true : undefined}
      >
        <Lines
          {...lines}
          before={({ id }, number) => (
            <Choice
              type={isOne ? "radio" : "checkbox"}
              label={rightLabel(number)}
              isLabelHidden
              isSelected={rights.includes(id)}
              isDisabled={false}
              isInvalid={!isOne && errorMessage !== undefined}
              describedBy={undefined}
              name={ids.control}
              value={id}
              onChange={(isRight) => {
                onRight(id, isRight);
              }}
            />
          )}
        />
      </div>
      <FieldNotes
        ids={ids}
        description={undefined}
        errorMessage={errorMessage}
      />
    </div>
  );
}
