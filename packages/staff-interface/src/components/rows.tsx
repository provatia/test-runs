/**
 * A list of the staff interface: rows of what a thing is called, what is to
 * be known of it, and what is done with it, divided by lines, beside what
 * stands before it, such as a photo. On a narrow screen what is done stands
 * under the text.
 * A row is rendered again when it or the function that shows it is another
 * than at the last render, so a screen that keeps both renders none again.
 */
import { memo, type ReactNode } from "react";

/** The properties of a list of rows of type `Value`. */
export interface RowsProps<Value> {
  /** The accessible name of the list. */
  readonly label: string;
  /** The rows, in the order shown. */
  readonly rows: readonly Value[];
  /** The identifier of `row`, unique in the list. */
  readonly rowKey: (row: Value) => string;
  /** Whether other rows are awaited, and nothing is done with these. */
  readonly isAwaitingOthers?: boolean;
  /** Shows `row` as a {@link Row}. */
  readonly children: (row: Value) => ReactNode;
}

/** What `show` shows of `row`. */
function Shown<Value>({
  row,
  show,
}: {
  readonly row: Value;
  readonly show: (row: Value) => ReactNode;
}): ReactNode {
  return show(row);
}

/** The same, rendered again for another row or another function alone. */
export const KeptRow = memo(Shown) as typeof Shown;

/** A list of rows. */
export function Rows<Value>({
  label,
  rows,
  rowKey,
  isAwaitingOthers = false,
  children,
}: RowsProps<Value>): ReactNode {
  return (
    <ul className="provatia-rows" aria-label={label} inert={isAwaitingOthers}>
      {rows.map((row) => (
        <KeptRow key={rowKey(row)} row={row} show={children} />
      ))}
    </ul>
  );
}

/** The properties of a row. */
export interface RowProps {
  /** What stands before the rest, such as a portrait. */
  readonly figure?: ReactNode;
  /** What the thing is called: a text, or a link that the whole row follows. */
  readonly title: ReactNode;
  /** What is to be known of it. */
  readonly children?: ReactNode;
  /** A value that stands at the end of the row, such as a score. */
  readonly value?: ReactNode;
  /** What is done with it. */
  readonly actions?: ReactNode;
}

/** A row. */
export function Row({
  figure,
  title,
  children,
  value,
  actions,
}: RowProps): ReactNode {
  return (
    <li className="provatia-row">
      {figure}
      <div className="provatia-row-body">
        <div className="provatia-row-text">
          <div className="provatia-row-title provatia-cover">{title}</div>
          {children === undefined ? null : (
            <div className="provatia-row-note">{children}</div>
          )}
        </div>
        {value === undefined ? null : (
          <div className="provatia-row-value">{value}</div>
        )}
        {actions === undefined ? null : (
          <div className="provatia-row-actions">{actions}</div>
        )}
      </div>
    </li>
  );
}
