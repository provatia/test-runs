/** Entering candidates from a list. */
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH as WORDS } from "../../../../src/locales/candidates/english.ts";
import { ENGLISH as LISTS } from "../../../../src/locales/list-entry/english.ts";
import { ImportCandidates } from "../../../../src/screens/candidates/import.tsx";
import {
  answerRequests,
  buttonOf,
  giveList,
  shownButton,
  showScreen,
} from "../../../support.tsx";

const PATH = "/v1/candidate-records/import";
const LIST = "Number;Name;Groups\n;;\nP001;Siti Aminah;\nP002;Dewi Lestari;\n";

/** The texts of the cells of the table that `host` shows, by row. */
function cellsOf(host: HTMLElement): readonly (readonly string[])[] {
  return [...host.querySelectorAll("tbody tr")].map((row) =>
    [...row.children].map((cell) => cell.textContent),
  );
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
  giveList(host, "Number,Name\nP001,Siti Aminah\n", "corrected.csv");
  await expect
    .poll(() => cellsOf(host))
    .toEqual([["1", LISTS.headings.groups, "", LISTS.missing]]);
});

test("whoever holds a number under another name is renamed only once that is ticked, which says what it does", async () => {
  const requests = answerRequests(() => ({
    created: 1,
    changed: 1,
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
