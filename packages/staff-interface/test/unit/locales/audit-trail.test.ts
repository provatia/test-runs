import { expect, test } from "vitest";

import GUIDE from "../../../../../docs/platform-api/audit.md?raw";
import { ENGLISH as SETTINGS } from "../../../src/locales/settings/english.ts";

/**
 * The actions the table of `docs/platform-api/audit.md`, "What is
 * recorded", lists in its second column.
 */
function documentedActions(): readonly string[] {
  const section = GUIDE.split("\n## What is recorded\n")[1] ?? "";
  return (section.split("\n## ")[0] ?? "")
    .split("\n")
    .filter((line) => line.startsWith("| "))
    .flatMap(
      (row) => row.split("|")[2]?.match(/(?<=`)[a-z_]+\.[a-z_]+(?=`)/g) ?? [],
    )
    .sort();
}

test("every action the guide lists has a name, and no other", () => {
  expect(Object.keys(SETTINGS.auditTrail.actions).sort()).toEqual([
    ...new Set(documentedActions()),
  ]);
});
