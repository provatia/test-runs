import { expect, test } from "vitest";

import { timeZoneName } from "../../../src/locales/time-zone.ts";

/** platform/staff-interface/accessibility#Time zones by the names people give them */
test("a zone of Indonesia is WIB, WITA, or WIT in either language, and any other is called as the language calls it", () => {
  const namesIn = (language: string) =>
    [
      "Asia/Jakarta",
      "Asia/Pontianak",
      "Asia/Makassar",
      "Asia/Jayapura",
      "Asia/Singapore",
    ].map((zone) => timeZoneName(language, zone));
  expect(namesIn("en")).toEqual([
    "WIB",
    "WIB",
    "WITA",
    "WIT",
    "Singapore Time",
  ]);
  expect(namesIn("id")).toEqual([
    "WIB",
    "WIB",
    "WITA",
    "WIT",
    "Waktu Singapura",
  ]);
});
