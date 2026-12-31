import { expect, test } from "vitest";

import { holding } from "../../../../src/screens/examinations/filtered.ts";

test("a name or a number is found by a part of it as it is seen, whatever its case", () => {
  const entries = ["Budi Santoso 8002", "Citra Dewi 8003"];
  const found = (sought: string) => holding(entries, (entry) => entry, sought);
  for (const sought of ["80\u{200B}02", "80\u{200E}02", "bUDI\u{A0}s"]) {
    expect(found(sought)).toEqual(["Budi Santoso 8002"]);
  }
  expect(found("8004")).toEqual([]);
  expect(found("")).toBe(entries);
});
