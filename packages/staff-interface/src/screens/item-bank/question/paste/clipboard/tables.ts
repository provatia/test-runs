/** The tables of an HTML, of which those of statements come with the text. */
import { unsigned } from "../marked.ts";
import { ANSWER, ANSWER_COLUMN, EXPLANATION } from "../reading/answers.ts";
import { areKeys } from "../reading/lines.ts";
import { LETTERED } from "../reading/options.ts";
import { MAX_CELLS, plainCell, tableAt } from "../reading/table-rows.ts";

/** What each cell of a table that is shown holds. */
type Held = ReadonlyMap<Element, string>;

/** What stands in the text of an HTML for something that is no text. */
const LOSS = /\uFFFC\d+\uFFFC/g;

/**
 * Whether a table of `rows` only sets out options, answers, or explanations
 * beside one another, or the keys of questions. A cell that names one and holds
 * none may head a table of a question, and one letter may be the initial of a
 * name.
 */
export function isLayout(rows: readonly (readonly string[])[]): boolean {
  const lines = rows.flat().flatMap((cell) => cell.split("\n"));
  const letters = new Set(lines.map((line) => LETTERED.exec(line)?.[1]));
  return (
    ["A", "a"].some(
      (first, index) => letters.has(first) && letters.has("Bb".charAt(index)),
    ) ||
    lines.some(
      (line) => ANSWER.test(line) || Boolean(EXPLANATION.exec(line)?.[1]),
    ) ||
    areKeys(rows.map((row) => row.join("\t")).join("\n"))
  );
}

/**
 * What the rows of `table` hold, cell by cell, with an empty one for each more
 * that one takes; none for a row that is not shown.
 */
export function cellsOf(
  table: HTMLTableElement,
  held: Held,
): readonly (readonly string[])[] {
  return Array.from(table.rows, ({ cells }) =>
    Array.from(cells).flatMap((cell) => {
      const words = held.get(cell);
      return words === undefined
        ? []
        : Array.from({ length: cell.colSpan }, (_none, index) =>
            index === 0 ? words : "",
          );
    }),
  ).filter((row) => row.length > 0);
}

/** A cell as statements have it. Two are the same where one is merged. */
interface Cell {
  readonly words: string;
  /** Them with the signs of their looks. */
  readonly looked: string;
}

/** A cell of `said`, which has signs of looks. */
function cellOf(said: string): Cell {
  const looked = said.replaceAll(/\s+/g, " ").trim();
  const bare = unsigned(looked);
  const words = plainCell(bare);
  return { words, looked: words === bare ? looked : words };
}

/** A cell that says nothing. */
const NOTHING: Cell = { words: "", looked: "" };

/**
 * The cells of `table`, row by row, a merged one in each place that it takes;
 * none where a row is wider than statements have it. A program may leave out
 * the empty cells at the end of a row.
 */
function gridOf(
  table: HTMLTableElement,
  held: Held,
): readonly (readonly Cell[])[] {
  const rows = Array.from(table.rows, ({ cells }) =>
    Array.from(cells).filter((cell) => held.has(cell)),
  ).filter((cells) => cells.length > 0);
  const grid = rows.map((): Cell[] => []);
  for (const [index, cells] of rows.entries()) {
    let from = 0;
    for (const cell of cells) {
      while (grid[index]?.[from] !== undefined) {
        from += 1;
      }
      const end = from + cell.colSpan;
      if (end > MAX_CELLS) {
        return [];
      }
      const one = cellOf(held.get(cell) ?? "");
      // The words of a spreadsheet run over the empty cells beside them.
      const isAlone = /mso-ignore:\s*colspan/.test(
        cell.getAttribute("style") ?? "",
      );
      for (const places of grid.slice(index, index + (cell.rowSpan || 1))) {
        for (let place = from; place < end; place += 1) {
          places[place] = isAlone && place > from ? NOTHING : one;
        }
      }
      from = end;
    }
  }
  const width = Math.max(...grid.map((row) => row.length));
  return grid.map((row) =>
    Array.from({ length: width }, (_none, index) => row[index] ?? NOTHING),
  );
}

/**
 * The lines of `table`, whose cells hold what `held` says, if it is one of
 * statements. A cell as wide as the table stands before or behind them. Of
 * headings in several rows the last are those of the columns, and what one
 * above says stands before them, unless it says that answers stand there. A
 * picture alone in each cell that is to be ticked is a box, and is left out.
 */
export function tabledIn(
  table: HTMLTableElement,
  held: Held,
): string | undefined {
  const grid = gridOf(table, held);
  const isRow = (row: readonly Cell[]) => new Set(row).size > 1;
  const from = Math.max(grid.findIndex(isRow), 0);
  const to = grid.findLastIndex(isRow) + 1;
  const rows = grid.slice(from, to);
  const texts = rows.map((row) => row.map(({ words }) => words));
  // Two pictures are the same sign, which each cell to be ticked may have.
  const signs = texts.map((row) =>
    row.map((words) => words.replaceAll(LOSS, "\uFFFC")),
  );
  const tables = [0, 1, 2].map((row) => tableAt(signs, row));
  const head = tables.findIndex(
    (found) => found?.table.isWhole === true && found.end === rows.length,
  );
  const at = tables[head]?.at;
  if (at === undefined) {
    return undefined;
  }
  const above = rows
    .slice(0, head)
    .flat()
    .filter(
      (cell) => !rows[head]?.includes(cell) && !ANSWER_COLUMN.test(cell.words),
    );
  const alone = (cells: Iterable<Cell>) =>
    Array.from(new Set(cells), ({ looked }) => looked);
  return [
    ...alone([...grid.slice(0, from).flat(), ...above]),
    ...rows
      .slice(head)
      .map((row, line) =>
        row
          .map(({ words, looked }, index) =>
            index > at && words.replace(LOSS, "") === ""
              ? ""
              : index === at && line > 0
                ? looked
                : words,
          )
          .join("\t"),
      ),
    ...alone(grid.slice(to).flat()),
  ].join("\n");
}
