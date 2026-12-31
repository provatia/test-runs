import { pairs } from "@provatia/platform-testing/string-pairs";
import { expect, test } from "vitest";

import { loadLocale, shownLanguage } from "../../../src/language/language.ts";
import { ENGLISH as CANDIDATES } from "../../../src/locales/candidates/english.ts";
import { INDONESIAN as CANDIDATES_IN_INDONESIAN } from "../../../src/locales/candidates/indonesian.ts";
import { ENGLISH as SETTINGS } from "../../../src/locales/settings/english.ts";
import { INDONESIAN as SETTINGS_IN_INDONESIAN } from "../../../src/locales/settings/indonesian.ts";
import { ALL_ENGLISH, ALL_INDONESIAN } from "../../strings.ts";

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
  const strays = pairs(ALL_ENGLISH, ALL_INDONESIAN).filter(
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

/** platform/staff-interface/questions#Question that ends with a question mark */
test("a question stands in quotation marks in what is said of it, in either language", () => {
  const title = "Berapa setengah dari lima?";
  expect(ALL_INDONESIAN.itemBank.deleteTitle(title)).toBe(
    "Hapus “Berapa setengah dari lima?”?",
  );
  for (const words of [ALL_ENGLISH, ALL_INDONESIAN]) {
    const { assembly, content, exchange, itemBank, question, used } = words;
    for (const said of [
      itemBank.isDeleted(title),
      itemBank.previewTitle(title),
      content.chooseItem(title),
      used.annulOf(title),
      exchange.exchangeTitle(title),
      exchange.otherPoints(title, 1, 2),
      exchange.takesPlace("Mars", title),
      assembly.added(title),
      assembly.movedToSection(title, 1, "Planets"),
      question.likeness(title),
      words.results.changed.by.item(title, 2, "B and C", "09:00"),
      words.results.changed.annulled(title, "B and C", "09:00"),
      words.newTest.template.refused(title),
    ]) {
      expect(said).toContain(`“${title}”`);
    }
  }
});

test("a setting that says of something that it stays, or is the last, says so in both languages", () => {
  const strays = pairs(SETTINGS, SETTINGS_IN_INDONESIAN).filter(
    ([english, indonesian]) =>
      /\blast\b/i.test(english) !== /\bterakhir\b/i.test(indonesian) ||
      (/\bstays?\b/i.test(english) && !/\btetap\b/i.test(indonesian)) ||
      (/\btetap\b/i.test(indonesian) &&
        !/\b(?:stays?|keeps?|kept)\b/i.test(english)),
  );
  expect(strays).toEqual([]);
});

test("a number of thousands is written as each language writes it", () => {
  expect(CANDIDATES.imported.created(10_000)).toBe("10,000 added.");
  expect(CANDIDATES_IN_INDONESIAN.imported.created(10_000)).toContain("10.000");
});
