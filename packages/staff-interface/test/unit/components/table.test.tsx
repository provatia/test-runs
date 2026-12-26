import "@provatia/tokens/tokens.css";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { Button } from "../../../src/components/button.tsx";
import "../../../src/components/components.css";
import { Table, type TableColumn } from "../../../src/components/table.tsx";
import { showScreen } from "../../support.tsx";

test("a button in a cell, reached with the keyboard, is pressed with Enter and with Space", async () => {
  const pressed: string[] = [];
  const { host } = showScreen(
    <Table<string>
      label="Entries"
      columns={[
        { id: "name", name: "Name", isRowHeader: true, cell: (row) => row },
        {
          id: "action",
          name: "Action",
          cell: (row) => (
            <Button
              onPress={() => {
                pressed.push(row);
              }}
            >
              Admit
            </Button>
          ),
        },
      ]}
      rows={["Ani"]}
      rowKey={(row) => row}
    />,
  );
  // Tab reaches the table's region, which the arrow keys scroll, and then
  // the button.
  await userEvent.keyboard("{Tab}{Tab}");
  expect(document.activeElement).toBe(host.querySelector("button"));
  await userEvent.keyboard("{Enter}");
  await userEvent.keyboard(" ");
  expect(pressed).toEqual(["Ani", "Ani"]);
});

/** platform/staff-interface/accessibility#Table on a phone */
test("a table of 12 columns scrolls within its region on a tablet, and on a phone shows each value under the other beside its column's name", async () => {
  await page.viewport(700, 640);
  const { host } = showScreen(
    <Table<string>
      label="Results"
      columns={Array.from({ length: 12 }, (_, index) => ({
        id: `column-${String(index)}`,
        name: `Column ${String(index + 1)}`,
        isRowHeader: index === 0,
        cell: (row: string) => (index === 11 ? "" : `${row} ${String(index)}`),
      }))}
      rows={["Ani", "Budi"]}
      rowKey={(row) => row}
    />,
  );
  const region = page.getByRole("region", { name: "Results" }).element();
  expect(region.scrollWidth).toBeGreaterThan(region.clientWidth);
  expect(document.documentElement.scrollWidth).toBe(700);
  const cells = [...host.querySelectorAll("tbody tr:first-child > *")];
  const tops = () =>
    cells.map((cell) => Math.round(cell.getBoundingClientRect().top));
  // No short value wraps, so the row is one line.
  expect(new Set(tops()).size).toBe(1);
  await userEvent.keyboard("{Tab}{ArrowRight}");
  expect(document.activeElement).toBe(region);
  await expect.poll(() => region.scrollLeft).toBeGreaterThan(0);

  await page.viewport(320, 640);
  expect(region.scrollWidth).toBe(region.clientWidth);
  expect(document.documentElement.scrollWidth).toBe(320);
  expect(new Set(tops().slice(0, 11)).size).toBe(11);
  const [, second] = cells;
  expect(second && getComputedStyle(second, "::before").content).toContain(
    "Column 2",
  );
  expect(cells[11]?.checkVisibility()).toBe(false);
  await expect
    .element(page.getByRole("columnheader", { name: "Column 2", exact: true }))
    .toBeInTheDocument();
  // Of 12 cells in each of 2 rows, one names the row and one is empty.
  expect(page.getByRole("cell").all()).toHaveLength(20);
});

test("of a table of 1,000 rows, a change renders the rows it changes and no other", () => {
  interface Entry {
    readonly name: string;
    readonly state: string;
  }
  const rendered: string[] = [];
  const columns: readonly TableColumn<Entry>[] = [
    {
      id: "name",
      name: "Name",
      isRowHeader: true,
      cell: ({ name }) => {
        rendered.push(name);
        return name;
      },
    },
    { id: "state", name: "State", cell: ({ state }) => state },
  ];
  const entries: readonly Entry[] = Array.from(
    { length: 1000 },
    (_, index) => ({
      name: `Ani ${String(index + 1)}`,
      state: "absent",
    }),
  );
  const tableOf = (rows: readonly Entry[]) => (
    <Table<Entry>
      label="Entries"
      columns={columns}
      rows={rows}
      rowKey={({ name }) => name}
    />
  );
  const { host, show } = showScreen(tableOf(entries));
  const cells = () => host.querySelectorAll("tbody tr");
  expect(cells().length).toBe(1000);
  expect(new Set(rendered).size).toBe(1000);

  rendered.length = 0;
  show(tableOf([...entries]));
  expect(rendered).toEqual([]);

  const changed = entries.map((entry) =>
    entry.name === "Ani 500" ? { ...entry, state: "waiting" } : entry,
  );
  show(tableOf(changed));
  expect(cells()[499]?.textContent).toBe("Ani 500waiting");
  expect(new Set(rendered)).toEqual(new Set(["Ani 500"]));
});
