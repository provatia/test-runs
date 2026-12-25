import type { Meta, StoryObj } from "@storybook/react-vite";

import { Table, type TableColumn } from "../src/components/table.tsx";
import { FocusFrame, NO_RESPONSE, RightToLeftFrame } from "./support.tsx";

/** An entry of an examination, as the stories list them. */
interface ListedEntry {
  readonly reference: string;
  readonly name: string;
  readonly state: string;
}

/** The columns of the stories' table. */
const COLUMNS: readonly TableColumn<ListedEntry>[] = [
  {
    id: "reference",
    name: "Reference",
    isRowHeader: true,
    cell: (row) => row.reference,
  },
  { id: "name", name: "Name", cell: (row) => row.name },
  { id: "state", name: "State", cell: (row) => row.state },
];

/** The rows of the stories' table. */
const ROWS: readonly ListedEntry[] = [
  { reference: "2027-0041", name: "Ani Wulandari", state: "Waiting" },
  { reference: "2027-0042", name: "Budi Santoso", state: "Admitted" },
];

/** The 12 columns of a wide table, which add the mark of each of 9 items. */
const WIDE_COLUMNS: readonly TableColumn<ListedEntry>[] = [
  ...COLUMNS,
  ...Array.from({ length: 9 }, (_, index) => ({
    id: `item-${String(index + 1)}`,
    name: `Item ${String(index + 1)}`,
    cell: () => String(index % 5),
  })),
];

/**
 * `Table` is a native table, for what has more attributes than a row of a
 * list holds. One wider than the page scrolls within its region, which takes
 * the focus for the arrow keys to scroll it.
 */
const META: Meta<typeof Table<ListedEntry>> = {
  title: "Controls/Table",
  component: Table,
  parameters: {
    absentStates: {
      selected:
        "A table offers no selection of its own: a cell may hold a check box.",
      disabled: "A table takes no action to disable.",
      invalid: "A table shows values and refuses none.",
      held: NO_RESPONSE,
      "held while the connection is lost": NO_RESPONSE,
      saved: NO_RESPONSE,
      refused: NO_RESPONSE,
      "read-only": "A table shows values and takes none.",
      review: NO_RESPONSE,
    },
  },
  args: {
    label: "Entries",
    columns: COLUMNS,
    rows: ROWS,
    rowKey: (row) => row.reference,
  },
};

export default META;

type Story = StoryObj<typeof Table<ListedEntry>>;

/** Two entries. */
export const Default: Story = {};

/** The table's region with the focus, drawn with the focus ring. */
export const Focused: Story = {
  render: (args) => (
    <FocusFrame selector=".provatia-table-region">
      <Table {...args} />
    </FocusFrame>
  ),
};

/**
 * A table of 12 columns in a column 320 CSS pixels wide, which scrolls
 * within its region.
 */
export const Wide: Story = {
  args: { columns: WIDE_COLUMNS },
  render: (args) => (
    <div style={{ maxWidth: "var(--provatia-semantic-size-column)" }}>
      <Table {...args} />
    </div>
  ),
};

/** A table in a page laid out from right to left. */
export const RightToLeft: Story = {
  render: (args) => (
    <RightToLeftFrame>
      <Table {...args} />
    </RightToLeftFrame>
  ),
};
