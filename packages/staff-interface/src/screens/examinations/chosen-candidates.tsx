/** Candidates of whom some are chosen, to go on to another examination. */
import type { ReactNode } from "react";

import { CheckboxGroup, type FieldOption } from "../../components/index.ts";

/** The most who stand open to be chosen: more are counted first. */
const SHOWN = 10;

/**
 * The candidates `options`, called `label`, of whom `chosen` are ticked; many
 * are listed once `summary`, which counts them, is opened.
 */
export function ChosenCandidates({
  label,
  summary,
  options,
  chosen,
  onChoose,
}: {
  readonly label: string;
  readonly summary: string;
  readonly options: readonly FieldOption<string>[];
  readonly chosen: readonly string[];
  readonly onChoose: (chosen: readonly string[]) => void;
}): ReactNode {
  const group = (
    <CheckboxGroup
      label={label}
      options={options}
      value={chosen}
      onChange={onChoose}
    />
  );
  return options.length <= SHOWN ? (
    group
  ) : (
    <details className="staff-details">
      <summary>{summary}</summary>
      {group}
    </details>
  );
}
