/** Entering candidates from a list. */
import { expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ENGLISH as WORDS } from "../../../../src/locales/candidates/english.ts";
import { ENGLISH as LISTS } from "../../../../src/locales/list-entry/english.ts";
import { savedWorkbook } from "../../spreadsheets/saved.ts";
import { ImportCandidates } from "../../../../src/screens/candidates/import.tsx";
import {
  answerRequests,
  buttonOf,
  giveList,
  refused,
  shownButton,
  showScreen,
} from "../../../support.tsx";

const PATH = "/v1/candidate-records/import";
const LIST = "Number;Name;Groups\n;;\nP001;Siti Aminah;\nP002;Dewi Lestari;\n";

/** The texts of the cells of the table that `host` shows, by row. */
function cellsOf(
  host: HTMLElement,
  rows = "tbody tr",
): readonly (readonly string[])[] {
  return [...host.querySelectorAll(rows)].map((row) =>
    [...row.children].map((cell) => cell.textContent),
  );
}

/** The file that the last request sent. */
function lastSent(): Promise<string> | undefined {
  const body = vi.mocked(window).fetch.mock.lastCall?.[1]?.body;
  return body instanceof Blob ? body.text() : undefined;
}

/** platform/staff-interface/actions#Faults of three rows */
test("a fault that the platform finds stands at the row of the spreadsheet, with what stands there and what may", async () => {
  const requests = answerRequests(() =>
    Response.json(
      {
        status: 422,
        code: "invalid_request",
        detail: "rows are invalid",
        errors: [{ row: 2, column_name: "name", detail: "must not" }],
      },
      {
        status: 422,
        headers: { "Content-Type": "application/problem+json" },
      },
    ),
  );
  const { host } = showScreen(<ImportCandidates />);
  giveList(host, LIST, "january.csv");
  await expect
    .poll(() => cellsOf(host))
    .toEqual([["4", LISTS.headings.name, "Dewi Lestari", LISTS.rules.name]]);
  expect(host.querySelector("h1")?.textContent).toBe(LISTS.toCorrect(1));
  expect(host.textContent).toContain(LISTS.ofLines(2, "january.csv"));
  expect(host.textContent).not.toContain("must not");
  expect(requests()).toEqual([`${PATH}?preview=true&replace_names=true`]);

  // The button of the refused list takes the corrected one.
  giveList(host, "Kode;Name\nP001;Siti Aminah\n", "corrected.csv");
  await expect
    .poll(() => cellsOf(host))
    .toEqual([["1", LISTS.headings.reference, "", LISTS.missing]]);
  expect(host.textContent).toContain(LISTS.notRead("“Kode”"));
});

/** platform/staff-interface/actions#Two faults in one row */
test("a row with two faults is one to correct, on the screen and in the name of the table", async () => {
  answerRequests(() =>
    Response.json(
      {
        status: 422,
        code: "invalid_request",
        detail: "rows are invalid",
        errors: ["reference", "name"].map((column) => ({
          row: 1,
          column_name: column,
          detail: "must not be empty",
        })),
      },
      { status: 422, headers: { "Content-Type": "application/problem+json" } },
    ),
  );
  const { host } = showScreen(<ImportCandidates />);
  giveList(host, "Number;Name\n=1;=2\n", "x-1.csv");
  await expect.poll(() => cellsOf(host)).toHaveLength(2);
  expect(host.querySelector("h1")?.textContent).toBe(LISTS.toCorrect(1));
  await expect
    .element(page.getByRole("region", { name: LISTS.toCorrect(1) }))
    .toBeVisible();
});

/**
 * platform/staff-interface/actions#Error of a formula in separated values
 * platform/staff-interface/actions#Lines within a cell
 */
test("the error of a formula is refused in every column, and a line that breaks among groups", async () => {
  answerRequests(() => ({
    created: 3,
    changed: 0,
    regrouped: 0,
    unchanged: 0,
    renamed: [],
    score_reports: 0,
  }));
  const { host } = showScreen(<ImportCandidates />);
  const list =
    'Number,Name,Groups\nP1,#REF!,X\nP2,Budi,#N/A\n#N/A,Ani,\nP4,"Siti\nAminah","XII\nPagi"\n';
  giveList(host, list, "x-1.csv");
  const { headings, formulaError, broken } = LISTS;
  await expect
    .poll(() => cellsOf(host))
    .toEqual([
      ["2", headings.name, "#REF!", formulaError],
      ["3", headings.groups, "#N/A", formulaError],
      ["4", headings.reference, "#N/A", formulaError],
      ["5", headings.groups, "XII Pagi", broken],
    ]);
});

/** platform/staff-interface/actions#Two without a number */
test("lines without a number are not said to have that of another", async () => {
  answerRequests(() =>
    Response.json(
      {
        status: 422,
        code: "invalid_request",
        detail: "rows are invalid",
        errors: [1, 2].map((row) => ({
          row,
          column_name: "reference",
          detail: "must not be empty",
        })),
      },
      { status: 422, headers: { "Content-Type": "application/problem+json" } },
    ),
  );
  const { host } = showScreen(<ImportCandidates />);
  giveList(host, "Number;Name\n;Siti Aminah\n;Dewi Lestari\n", "x-1.csv");
  const { headings, rules } = LISTS;
  await expect
    .poll(() => cellsOf(host))
    .toEqual([
      ["2", headings.reference, "", rules.reference],
      ["3", headings.reference, "", rules.reference],
    ]);
});

/** platform/staff-interface/actions#List as a school has it */
test("a list as a school has it shows its first lines and its last, which column was read as what, and which were not", async () => {
  answerRequests(() => ({
    created: 36,
    changed: 0,
    regrouped: 0,
    unchanged: 0,
    renamed: [],
    score_reports: 0,
  }));
  const { host } = showScreen(<ImportCandidates />);
  const students = Array.from({ length: 36 }, (_, place) => {
    const count = String(place + 1);
    return `${count};2027-${count.padStart(4, "0")};Siswa ${count};X-1;P`;
  });
  giveList(
    host,
    [
      "DAFTAR SISWA KELAS X-1;;;;",
      "No;NIS;Nama Siswa;Kelas;L/P",
      ...students,
    ].join("\n"),
    "kelas.csv",
  );
  const enter = await shownButton(host, WORDS.import(36));
  const { reference, name, groups } = LISTS.headings;
  expect(cellsOf(host, "tr")).toEqual([
    [
      LISTS.named(reference, "NIS"),
      LISTS.named(name, "Nama Siswa"),
      LISTS.named(groups, "Kelas"),
    ],
    ["2027-0001", "Siswa 1", "X-1"],
    ["2027-0002", "Siswa 2", "X-1"],
    ["2027-0003", "Siswa 3", "X-1"],
    ["2027-0036", "Siswa 36", "X-1"],
  ]);
  expect(host.textContent).toContain(LISTS.between(32));
  expect(host.textContent).toContain(LISTS.notRead("“No” and “L/P”"));

  await userEvent.click(enter);
  await expect
    .poll(lastSent)
    .toContain("reference,name,groups\r\n2027-0001,Siswa 1,X-1\r\n");
});

/** platform/staff-interface/actions#One class of a school's list */
test("lines that the file hides are said to be among those entered", async () => {
  answerRequests(() => ({
    created: 3,
    changed: 0,
    regrouped: 0,
    unchanged: 0,
    renamed: [],
    score_reports: 0,
  }));
  const row = (cells: string, hidden = "") =>
    `<row${hidden}>${cells
      .split(";")
      .map((text) => `<c t="inlineStr"><is><t>${text}</t></is></c>`)
      .join("")}</row>`;
  const file = await savedWorkbook(
    [
      row("Number;Name"),
      row("P001;Siti Aminah", ' hidden="1"'),
      row("P002;Dewi Lestari"),
      row("P003;Budi Santoso", ' hidden="true"'),
    ].join(""),
    {},
  );
  const { host } = showScreen(<ImportCandidates />);
  giveList(host, file, "school.xlsx");
  await shownButton(host, WORDS.import(3));
  expect(host.textContent).toContain(LISTS.hidden(2));
});

/**
 * platform/staff-interface/candidates#Class entered again
 * platform/staff-interface/candidates#Names corrected in a list
 */
test("a list says how many leave other groups, and of whom it renames alone nothing of groups", async () => {
  const { created, renamed, regrouped } = WORDS.wouldImport;
  for (const [answer, said] of [
    [{ created: 2, regrouped: 36, renamed: [] }, [created(2), regrouped(36)]],
    [
      {
        created: 0,
        regrouped: 0,
        renamed: [{ reference: "P001", name: "Siti Amina" }],
      },
      [renamed(1)],
    ],
  ] as const) {
    answerRequests(() => ({
      changed: answer.regrouped + answer.renamed.length,
      unchanged: 0,
      score_reports: 0,
      ...answer,
    }));
    const { host } = showScreen(<ImportCandidates />);
    giveList(host, "Number;Name;Groups\nP001;Siti Aminah;X-1\n", "x-1.csv");
    await shownButton(host, WORDS.import(1));
    expect(
      [...host.querySelectorAll("p")].map(({ textContent }) => textContent),
    ).toContain(`${said.join(" ")} ${WORDS.notYet("x-1.csv")}`);
  }
});

test("a list without groups is sent without them, so that everyone stays in theirs", async () => {
  answerRequests(() => ({
    created: 0,
    changed: 0,
    regrouped: 0,
    unchanged: 1,
    renamed: [],
    score_reports: 0,
  }));
  const { host } = showScreen(<ImportCandidates />);
  giveList(host, "Number;Name;Groups\nP001;Siti Aminah;\n", "january.csv");
  await shownButton(host, WORDS.import(1));
  expect(await lastSent()).toBe("reference,name\r\nP001,Siti Aminah\r\n");
});

test("whoever holds a number under another name is renamed only once that is ticked, which says what it does", async () => {
  const requests = answerRequests(() => ({
    created: 1,
    changed: 1,
    regrouped: 0,
    unchanged: 0,
    renamed: [{ reference: "P001", name: "Budi Santoso" }],
    score_reports: 1,
  }));
  const { host } = showScreen(<ImportCandidates />);
  giveList(host, LIST, "january.csv");
  const enter = await shownButton(host, WORDS.import(2));
  expect(host.textContent).toContain(
    WORDS.becomes("Budi Santoso", "Siti Aminah"),
  );
  expect(host.textContent).toContain(WORDS.replaceNamesConsequence(1));
  await userEvent.click(enter);
  await expect.poll(() => host.textContent).toContain(WORDS.replaceNamesRule);
  expect(requests()).toHaveLength(1);

  host.querySelector<HTMLInputElement>("[type=checkbox]")?.click();
  await userEvent.click(buttonOf(host, WORDS.import(2)));
  await expect
    .poll(requests)
    .toEqual([
      `${PATH}?preview=true&replace_names=true`,
      `${PATH}?replace_names=true`,
    ]);
});

/** platform/staff-interface/candidates#Name corrected while a list is looked at */
test("a list is not entered once a colleague has corrected a name of it, and shows what it would change then", async () => {
  const held = { name: "Siti Aminah", tag: '"1"' };
  const requests = answerRequests((path, _, headers) => {
    const renamed =
      held.tag === '"1"' ? [] : [{ reference: "P001", name: held.name }];
    return path.includes("preview=") || headers.get("if-match") === held.tag
      ? Response.json(
          {
            created: 0,
            changed: renamed.length,
            regrouped: 0,
            unchanged: 2 - renamed.length,
            renamed,
            score_reports: 0,
          },
          { headers: { ETag: held.tag } },
        )
      : refused(412, "precondition_failed");
  });
  const { host } = showScreen(<ImportCandidates />);
  giveList(host, LIST, "january.csv");
  const enter = await shownButton(host, WORDS.import(2));
  expect(host.textContent).toContain(WORDS.wouldImport.unchanged(2));
  Object.assign(held, { name: "Siti Amina", tag: '"2"' });
  await userEvent.click(enter);

  await expect.poll(() => host.textContent).toContain(WORDS.changedSince);
  expect(host.textContent).toContain(
    WORDS.becomes("Siti Amina", "Siti Aminah"),
  );
  await userEvent.click(buttonOf(host, WORDS.import(2)));
  await expect.poll(() => host.textContent).toContain(WORDS.replaceNamesRule);
  host.querySelector<HTMLInputElement>("[type=checkbox]")?.click();
  await userEvent.click(buttonOf(host, WORDS.import(2)));
  const look = `${PATH}?preview=true&replace_names=true`;
  await expect
    .poll(requests)
    .toEqual([look, PATH, look, `${PATH}?replace_names=true`]);
});
