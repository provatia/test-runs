/**
 * A table of the staff interface, for what has more attributes than a row
 * of a list holds. It stands in a region that scrolls within the page when
 * the table is wider than it, and takes the focus, so that the arrow keys
 * scroll it. On a narrow screen each row stands as its values under one
 * another, each beside its column's name. That layout takes the meaning of a
 * table's elements from them in some browsers, so each states its role.
 * A row is rendered again when the row or the columns are others than at the
 * last render, so a screen that keeps both renders none of them again.
 */
import "./table.css";
import { memo, type ReactNode } from "react";

/** A column of a table of rows of type `Value`. */
export interface TableColumn<Value> {
  /** The column's identifier, unique in the table. */
  readonly id: string;
  /** What the column's header shows. */
  readonly name: string;
  /** Whether a cell of the column names its row. */
  readonly isRowHeader?: boolean;
  /** What the column's cell of `row` shows. */
  readonly cell: (row: Value) => ReactNode;
}

/** The properties of a table. */
export interface TableProps<Value> {
  /** The accessible name of the table and of its region. */
  readonly label: string;
  /**
   * The columns, in the order shown; one at least names its row. A cell
   * shows what it did at the last render while these and its row are the
   * same, so a cell that shows anything else is given with other columns.
   */
  readonly columns: readonly TableColumn<Value>[];
  /** The rows, in the order shown. */
  readonly rows: readonly Value[];
  /** The identifier of `row`, unique in the table. */
  readonly rowKey: (row: Value) => string;
}

/** The longest text of a cell that stays on one line, such as a time. */
const SHORT = 20;

/** The row of `row`. */
function TableRow<Value>({
  columns,
  row,
}: {
  readonly columns: readonly TableColumn<Value>[];
  readonly row: Value;
}): ReactNode {
  return (
    <tr role="row">
      {columns.map(({ id, name, isRowHeader, cell }) => {
        const shown = cell(row);
        const properties = {
          "data-name": name,
          "data-short":
            typeof shown === "string" && shown.length <= SHORT
              ? true
              : undefined,
        };
        return isRowHeader === true ? (
          <th key={id} scope="row" role="rowheader" {...properties}>
            {shown}
          </th>
        ) : (
          <td key={id} role="cell" {...properties}>
            {shown}
          </td>
        );
      })}
    </tr>
  );
}

/** The same, rendered again for another row or other columns alone. */
const KeptRow = memo(TableRow) as typeof TableRow;

/** A table. */
export function Table<Value>({
  label,
  columns,
  rows,
  rowKey,
}: TableProps<Value>): ReactNode {
  return (
    <div
      className="provatia-table-region"
      role="region"
      aria-label={label}
      tabIndex={0}
    >
      <table className="provatia-table" role="table" aria-label={label}>
        <thead role="rowgroup">
          <tr role="row">
            {columns.map(({ id, name }) => (
              <th key={id} scope="col" role="columnheader">
                {name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody role="rowgroup">
          {rows.map((row) => (
            <KeptRow key={rowKey(row)} columns={columns} row={row} />
          ))}
        </tbody>
      </table>
    </div>
  );
}
