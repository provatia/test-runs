/** The answers of statements, each judged by one of the same columns. */
import { isBlank } from "../words.ts";
import {
  type Asked,
  columnOf,
  type Fault,
  lineOf,
  type Place,
  pointsForOf,
  type Stated,
  undescribed,
  written,
} from "./asked.ts";
import { chooseFaults, chooseMembers, chooseOf } from "./choose.ts";

/** The most columns of statements that the platform takes. */
export const MAX_COLUMNS = 5;

/** What the statements of `asked` lack. */
export function statementFaults(asked: Asked, place: Place): readonly Fault[] {
  const { columns, statements } = asked;
  const { length } = written(statements);
  const faults: Fault[] = [];
  if (written(columns).length < 2) {
    const [empty] = columns.filter(({ text }) => isBlank(text));
    faults.push({ kind: "columns", at: place(`column-${empty?.id ?? ""}`) });
  }
  const [first] = statements;
  if (length === 0 && first !== undefined) {
    faults.push({ kind: "statements", at: place(`statement-${first.id}`) });
  }
  const judged = new Set(written(columns).map(({ id }) => id));
  for (const { id, right } of written(statements)) {
    if (right === undefined || !judged.has(right)) {
      faults.push({ kind: "statement", at: place(`judged-${id}`) });
    }
  }
  return [
    ...faults,
    ...undescribed(columns, "column", place),
    ...undescribed(statements, "statement", place),
    ...chooseFaults(asked, length, length, place),
  ];
}

/** The members of the statements of `asked`, which is whole. */
export function statementMembers(asked: Asked): object {
  return {
    columns: written(asked.columns).map(columnOf),
    statements: written(asked.statements).map((statement) => ({
      ...lineOf(statement),
      right: [statement.right],
    })),
    ...pointsForOf(asked),
    ...chooseMembers(asked),
  };
}

/** What a draft holds of the statements of `question`. */
export function statementsOf({
  columns,
  statements,
  points_for: pointsFor = "all",
  choose,
}: Stated<"statements">): Partial<Asked> {
  return {
    columns,
    statements: statements.map(({ id, text, right }) => ({
      id,
      text,
      right: right[0],
    })),
    pointsFor,
    choose: chooseOf(choose),
  };
}
