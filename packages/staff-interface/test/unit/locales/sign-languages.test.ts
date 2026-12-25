import { expect, test } from "vitest";

import { SIGN_LANGUAGES as IN_ENGLISH } from "../../../src/locales/sign-languages/english.ts";
import { SIGN_LANGUAGES as IN_INDONESIAN } from "../../../src/locales/sign-languages/indonesian.ts";
import { signLanguageOptions } from "../../../src/language/languages.ts";

test("each sign language has one name of its own in both languages of the interface", () => {
  const codes = (names: typeof IN_ENGLISH) => names.map(([code]) => code);
  expect(codes(IN_INDONESIAN).toSorted()).toEqual(codes(IN_ENGLISH).toSorted());
  for (const names of [IN_ENGLISH, IN_INDONESIAN]) {
    expect(new Set(codes(names)).size).toBe(names.length);
    expect(new Set(names.map(([, name]) => name)).size).toBe(names.length);
  }
});

test("a country with several sign languages has each of them to choose", () => {
  const values = signLanguageOptions(IN_ENGLISH, "en").map(
    ({ value }) => value,
  );
  // Those of Canada, Belgium, and Switzerland.
  for (const code of ["ase", "fcs", "sfb", "vgt", "sgg", "ssr", "slf"]) {
    expect(values).toContain(code);
  }
});
