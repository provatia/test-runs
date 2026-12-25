import { pairs } from "@provatia/platform-testing/string-pairs";
import { expect, test } from "vitest";

import { loadLocale, shownLanguage } from "../../../src/language/language.ts";
import { ENGLISH as CANDIDATES } from "../../../src/locales/candidates/english.ts";
import { INDONESIAN as CANDIDATES_IN_INDONESIAN } from "../../../src/locales/candidates/indonesian.ts";
import { ENGLISH } from "../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../src/locales/examinations/english.ts";
import { INDONESIAN as EXAMINATIONS_IN_INDONESIAN } from "../../../src/locales/examinations/indonesian.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import { ENGLISH as ITEM_BANK } from "../../../src/locales/item-bank/english.ts";
import { INDONESIAN as ITEM_BANK_IN_INDONESIAN } from "../../../src/locales/item-bank/indonesian.ts";
import { ENGLISH as SETTINGS } from "../../../src/locales/settings/english.ts";
import { INDONESIAN as SETTINGS_IN_INDONESIAN } from "../../../src/locales/settings/indonesian.ts";

test("a staff member's choice is shown whatever the browser prefers", () => {
  expect(shownLanguage("id", ["en-GB", "en"])).toBe("id");
  expect(shownLanguage("en", ["id-ID"])).toBe("en");
});

test("without a choice, the first of the browser's languages with a locale is shown", () => {
  expect(shownLanguage(null, ["ja-JP", "id-ID", "en-US"])).toBe("id");
  expect(shownLanguage(null, ["ID"])).toBe("id");
});

/** platform/staff-interface/accessibility#Browser language without a locale */
test("without a choice or a browser language with a locale, English is shown", () => {
  expect(shownLanguage(null, ["ja-JP", "ja"])).toBe("en");
  expect(shownLanguage(null, [])).toBe("en");
});

test("the locale loaded for a language is that language's", async () => {
  expect((await loadLocale("id")).language).toBe("id");
  expect((await loadLocale("en")).language).toBe("en");
});

test("in Indonesian, a score is skor and a mark is nilai", () => {
  const nilai = /\b(?:di|me|pe)?nilai/i;
  const strays = [
    ...pairs(ENGLISH, INDONESIAN),
    ...pairs(CANDIDATES, CANDIDATES_IN_INDONESIAN),
    ...pairs(EXAMINATIONS, EXAMINATIONS_IN_INDONESIAN),
    ...pairs(ITEM_BANK, ITEM_BANK_IN_INDONESIAN),
    ...pairs(SETTINGS, SETTINGS_IN_INDONESIAN),
  ].filter(
    ([english, indonesian]) =>
      (/\bscores?\b/i.test(english) &&
        nilai.test(indonesian) &&
        !/\bskor/i.test(indonesian)) ||
      (/\bmarks?\b/i.test(english) &&
        /\bskor/i.test(indonesian) &&
        !nilai.test(indonesian)),
  );
  expect(strays).toEqual([]);
});

test("a number of thousands is written as each language writes it", () => {
  expect(CANDIDATES.imported.created(10_000)).toBe("10,000 added.");
  expect(CANDIDATES_IN_INDONESIAN.imported.created(10_000)).toContain("10.000");
});
