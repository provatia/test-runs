import type { Me } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { areasOf } from "../../../src/navigation/areas.ts";

/** The names of the areas of a staff member of `role`, given `scopes`. */
function names(
  role: Me["roles"][number],
  scopes: Me["scopes"],
): readonly string[] {
  return areasOf({ roles: [role], scopes }).map(({ name }) => name);
}

test("a marker arrives at the examinations, and is shown nothing else", () => {
  expect(names("marker", ["marks:write"])).toEqual(["examinations"]);
});

test("an author arrives at the questions, and is shown nothing else", () => {
  expect(names("author", ["content:read", "content:write"])).toEqual([
    "itemBank",
  ]);
});

test("an invigilator arrives at the examinations, and is shown the candidates too", () => {
  expect(
    names("invigilator", ["candidates:read", "examinations:read"]),
  ).toEqual(["examinations", "candidates"]);
});

test("the settings are the administrator role's, whatever the scopes", () => {
  expect(names("administrator", [])).toEqual(["settings"]);
  expect(names("invigilator", ["records:delete"])).toEqual([]);
});
