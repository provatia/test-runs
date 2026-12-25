import { expect, test } from "vitest";

import { isLanguage } from "../../../src/accessibility/languages.ts";

test("a tag names a language it equals or truncates, ignoring case", () => {
  expect(isLanguage("EN", "en-GB")).toBe(true);
  expect(isLanguage("en-gb", "en-GB")).toBe(true);
  expect(isLanguage("en-US", "en-GB")).toBe(false);
});

test("a truncation drops a single-character subtag with the subtag after it", () => {
  expect(isLanguage("en-x", "en-x-legacy")).toBe(false);
  expect(isLanguage("en", "en-x-legacy")).toBe(true);
});
