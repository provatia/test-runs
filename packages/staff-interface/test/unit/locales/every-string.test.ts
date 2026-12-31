import { expect, test } from "vitest";

/** The strings of the interface, by the file that holds them. */
const STRINGS = import.meta.glob<object>(
  "../../../src/locales/**/{english,indonesian}.ts",
  { eager: true },
);

test('no string says "item bank", in either language', () => {
  const said = Object.entries(STRINGS).map(
    ([file, strings]) =>
      [
        file,
        JSON.stringify(strings, (_, value: unknown) =>
          // The source of a string that takes arguments holds its words.
          typeof value === "function" ? String(value) : value,
        ),
      ] as const,
  );
  expect(said.length).toBeGreaterThan(20);
  expect(
    said.filter(([, words]) => /item bank|bank soal/i.test(words)),
  ).toEqual([]);
});
